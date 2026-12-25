use super::*;

struct Fake { dir: PathBuf, e: Env }
impl Drop for Fake { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.dir); } }
fn fake(tag: &str) -> Fake {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("pas_ai_{}_{}_{}", tag, std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let _ = fs::remove_dir_all(&dir);
    let home = dir.join("김 작가");
    let e = Env { appdata: home.join("AppData").join("Roaming"), local: home.join("AppData").join("Local"), exe: dir.join("배포").join(exe_name()), ver: "PAS v2.6.22".into(), home, ..Env::default() };
    put_file(&e.exe, b"fake pas program");
    Fake { dir, e }
}
fn put_file(p: &Path, b: &[u8]) { fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, b).unwrap(); }
/// 설정 폴더의 모든 파일 (사본 빼고)
fn files(d: &Path) -> Vec<PathBuf> {
    fs::read_dir(d).map(|r| r.flatten().map(|x| x.path()).filter(|p| !p.to_string_lossy().ends_with(".bak")).collect()).unwrap_or_default()
}
fn state(e: &Env, id: &str) -> &'static str { apps(e).into_iter().find(|a| a.id == id).unwrap().state }
fn baks(p: &Path) -> Vec<Vec<u8>> {
    let n = format!("{}.", p.file_name().unwrap().to_string_lossy());
    fs::read_dir(p.parent().unwrap()).unwrap().flatten().filter(|x| { let f = x.file_name().to_string_lossy().to_string(); f.starts_with(&n) && f.ends_with(".bak") }).map(|x| fs::read(x.path()).unwrap()).collect()
}

fn json_cases() -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = [
        "", "{}", "{}\n", "{ \"mcpServers\": {} }", "{\"numStartups\":3,\"mcpServers\":{\"keep\":{\"command\":\"k\"}}}",
        "{\r\n    \"big\": 123456789012345678901234567890,\r\n    \"f\": 1.00,\r\n    \"u\": \"\\uac00\",\r\n    \"d\": 1, \"d\": 2\r\n}\r\n",
        "// 내 설정\n{\n\t\"theme\": \"dark\", // 색\n\t\"mcpServers\": {\n\t\t\"other\": { \"command\": \"x\", },\n\t},\n}\n",
        "{\n  \"mcpServers\": {\n  }\n}", "\n\n{\"a\": \"한글 경로 C:\\\\내 폴더\"}\n\n",
    ].iter().map(|s| s.as_bytes().to_vec()).collect();
    let text = "{\r\n  \"a\": \"가\"\r\n}\r\n";
    for enc in [Enc::Bom, Enc::U16Le, Enc::U16Be] { v.push(encode(text, enc)); }
    v
}
fn toml_cases() -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = ["", "model = \"o3\"\n", "model = \"o3\"", "a = 1\r\n\r\n[mcp_servers.other]\r\ncommand = \"keep\"\r\n",
        "# 메모\n[mcp_servers.other] # 남의 것\ncommand = 'o'\n\n# 끝에 적은 메모\n", "s = \"\"\"\n[mcp_servers.pas]\n\"\"\"\n[[p]]\nn = 1\n\n\n"].iter().map(|s| s.as_bytes().to_vec()).collect();
    for enc in [Enc::Bom, Enc::U16Le, Enc::U16Be] { v.push(encode("# 설정\r\nm = 1\r\n", enc)); }
    v
}

/// 가장 엄한 시험: 연결 → (두 번 연결) → 풀기 뒤 파일이 바이트까지 같음
fn round(id: &str, rel: &str, start: Option<&[u8]>) {
    let f = fake(id);
    let e = &f.e;
    let p = e.home.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    if let Some(b) = start { fs::write(&p, b).unwrap(); }
    let msg = connect(e, id, false).unwrap_or_else(|m| panic!("{id} {m}: {:?}", start.map(String::from_utf8_lossy)));
    assert!(msg.starts_with("연결했습니다"), "{msg}");
    assert_eq!(state(e, id), "connected", "{:?}", String::from_utf8_lossy(&fs::read(&p).unwrap()));
    let after = fs::read(&p).unwrap();
    if let Some(b) = start {
        assert_eq!(baks(&p), vec![b.to_vec()], "원본 사본");
        assert_eq!(decode(b).unwrap().1, decode(&after).unwrap().1, "인코딩 유지");
    }
    assert_eq!(connect(e, id, false).unwrap(), "이미 등록됨");
    assert_eq!(fs::read(&p).unwrap(), after);
    assert!(disconnect(e, id).unwrap().starts_with("풀었습니다"));
    assert_eq!(fs::read(&p).ok().as_deref(), start, "풀면 원본 그대로; 연결한 모습 {:?}", String::from_utf8_lossy(&after));
    if let Some(b) = start { assert!(baks(&p).iter().any(|x| x == b), "같은 초에 두 번 고쳐도 원본 사본이 남음"); }
    assert!(!files(p.parent().unwrap()).iter().any(|x| x.to_string_lossy().contains("pas-tmp")));
}

#[test]
fn connect_disconnect_same_bytes() {
    for (id, rel) in [("claude-code", ".claude.json"), ("cursor", ".cursor/mcp.json"), ("lmstudio", ".lmstudio/mcp.json"), ("windsurf", ".codeium/windsurf/mcp_config.json"),
        ("antigravity", ".gemini/config/mcp_config.json"), ("gemini", ".gemini/settings.json"), ("copilot", ".copilot/mcp-config.json"), ("claude-desktop", "AppData/Roaming/Claude/claude_desktop_config.json")] {
        for c in json_cases() { round(id, rel, Some(&c)); }
        if id != "claude-code" { round(id, rel, None); }
    }
    for (id, rel) in [("codex", ".codex/config.toml"), ("grok", ".grok/config.toml")] {
        for c in toml_cases() { round(id, rel, Some(&c)); }
        round(id, rel, None);
    }
}

/// 연결한 뒤 앱이 설정을 고쳤어도, 풀 때 우리 항목만 빠지고 새로 생긴 것 · 주석은 남음
#[test]
fn disconnect_after_app_wrote_keeps_its_changes() {
    for (id, rel, start, add, from) in [
        ("claude-code", ".claude.json", "{\n  \"a\": 1\n}\n", "{\n  \"new\": 2, // 뒤에 적음\n", "{\n"),
        ("codex", ".codex/config.toml", "a = 1\n", "# 뒤에 적음\nnew = 2\n", ""),
    ] {
        let f = fake(id);
        let p = f.e.home.join(rel);
        put_file(&p, start.as_bytes());
        connect(&f.e, id, false).unwrap();
        let s = fs::read_to_string(&p).unwrap();
        fs::write(&p, if from.is_empty() { format!("{add}{s}") } else { s.replacen(from, add, 1) }).unwrap();
        disconnect(&f.e, id).unwrap();
        let out = fs::read_to_string(&p).unwrap();
        assert!(out.contains("뒤에 적음") && out.contains("new") && !out.contains("pas"), "{out}");
    }
}

#[test]
fn foreign_pas_is_never_touched() {
    for (id, rel, s) in [("cursor", ".cursor/mcp.json", "{\"mcpServers\":{\"pas\":{\"command\":\"python\",\"args\":[\"mine.py\"]}}}"),
        ("cursor", ".cursor/mcp.json", "{\"mcpServers\":{\"pas\":{\"command\":\"/opt/other/pas\",\"args\":[\"serve\"]}}}"),
        ("codex", ".codex/config.toml", "[mcp_servers.pas]\ncommand = \"node\"\n")] {
        let f = fake(id);
        let p = f.e.home.join(rel);
        put_file(&p, s.as_bytes());
        assert_eq!(state(&f.e, id), "foreign");
        assert!(connect(&f.e, id, false).unwrap_err().contains("다른 연결"));
        assert_eq!(disconnect(&f.e, id).unwrap(), "연결된 것이 없어 그대로 두었습니다");
        assert!(test(&f.e, id).is_err(), "남의 것은 실행하지 않음");
        assert_eq!(fs::read_to_string(&p).unwrap(), s);
        assert!(baks(&p).is_empty());
    }
}

/// 내가 더한 옵션은 남고 command 만 바뀜
#[test]
fn old_entry_is_fixed_keeping_options() {
    let f = fake("fix");
    let old = f.e.pas_home().parent().unwrap().join("옛").join("PAS").join(exe_name()).to_string_lossy().to_string();
    let p = f.e.home.join(".codex/config.toml");
    let s = format!("[mcp_servers.pas]\ncommand = '{old}'\nargs = [\"mcp\", \"--폴더\", \"D:/작품\"]\nstartup_timeout_sec = 60\n");
    put_file(&p, s.as_bytes());
    assert_eq!(state(&f.e, "codex"), "broken");
    connect(&f.e, "codex", false).unwrap();
    let out = fs::read_to_string(&p).unwrap();
    assert_eq!(out, s.replace(&old, &f.e.installed().to_string_lossy()));
    assert_eq!(state(&f.e, "codex"), "connected");
    disconnect(&f.e, "codex").unwrap();
    assert!(!fs::read_to_string(&p).unwrap().contains("pas"));
}

#[test]
fn unreadable_is_left_alone_with_line_number() {
    for (id, rel, s) in [("cursor", ".cursor/mcp.json", &b"{\n \"a\": }\n"[..]), ("codex", ".codex/config.toml", &b"a = 1\nb = \n"[..]), ("cursor", ".cursor/mcp.json", &b"{\"a\":\"\xc7\xd1\"}"[..])] {
        let f = fake(id);
        let p = f.e.home.join(rel);
        put_file(&p, s);
        assert_eq!(state(&f.e, id), "unreadable");
        assert!(connect(&f.e, id, false).unwrap_err().contains("바꾸지 않았습니다"));
        assert!(disconnect(&f.e, id).is_err());
        assert_eq!(fs::read(&p).unwrap(), s);
    }
}

#[test]
fn readonly_is_refused() {
    let f = fake("ro");
    let p = f.e.home.join(".cursor/mcp.json");
    put_file(&p, b"{}");
    let mut m = fs::metadata(&p).unwrap().permissions();
    m.set_readonly(true);
    fs::set_permissions(&p, m).unwrap();
    assert!(connect(&f.e, "cursor", false).unwrap_err().contains("읽기 전용"));
    assert_eq!(fs::read(&p).unwrap(), b"{}");
}

#[cfg(unix)]
#[test]
fn symlink_stays_a_symlink_and_mode_stays() {
    use std::os::unix::fs::PermissionsExt;
    let f = fake("ln");
    let real_file = f.dir.join("dotfiles").join("claude.json");
    put_file(&real_file, b"{}\n");
    fs::set_permissions(&real_file, fs::Permissions::from_mode(0o600)).unwrap();
    fs::create_dir_all(&f.e.home).unwrap();
    let link = f.e.home.join(".claude.json");
    std::os::unix::fs::symlink(&real_file, &link).unwrap();
    connect(&f.e, "claude-code", false).unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    assert!(fs::read_to_string(&real_file).unwrap().contains("\"pas\""));
    assert_eq!(fs::metadata(&real_file).unwrap().permissions().mode() & 0o777, 0o600);
    disconnect(&f.e, "claude-code").unwrap();
    assert_eq!(fs::read(&real_file).unwrap(), b"{}\n");
}

#[test]
fn finds_new_places_and_env_folders() {
    let mut f = fake("places");
    let e = &f.e;
    let data = e.local.join("Claude-Data").join("claude_pzs8sxrjxfjjc");
    let store = e.local.join("Packages").join("Claude_pzs8sxrjxfjjc/LocalCache/Roaming/Claude");
    for d in [&data, &store] { put_file(&d.join("claude_desktop_config.json"), b"{}"); }
    connect(e, "claude-desktop", false).unwrap();
    for d in [&data, &store] { assert!(fs::read_to_string(d.join("claude_desktop_config.json")).unwrap().contains("\"pas\"")); }
    disconnect(e, "claude-desktop").unwrap();
    for d in [&data, &store] { assert_eq!(fs::read(d.join("claude_desktop_config.json")).unwrap(), b"{}"); }
    assert_eq!(state(e, "codex"), "none");
    assert!(connect(e, "codex", false).is_err());
    let moved = f.dir.join("옮긴 codex");
    fs::create_dir_all(&moved).unwrap();
    f.e.codex_home = Some(moved.clone());
    connect(&f.e, "codex", false).unwrap();
    assert!(fs::read_to_string(moved.join("config.toml")).unwrap().contains("[mcp_servers.pas]"));
    // VS Code 옛 자리의 우리 항목은 새 자리로
    let code = f.e.appdata.join("Code/User/mcp.json");
    let ourold = format!("{{\"servers\":{{\"pas\":{{\"command\":{},\"args\":[\"mcp\"]}},\"x\":{{}}}}}}", json!(f.e.installed().to_string_lossy()));
    put_file(&code, ourold.as_bytes());
    assert_eq!(state(&f.e, "copilot"), "old");
    connect(&f.e, "copilot", false).unwrap();
    assert_eq!(fs::read_to_string(&code).unwrap(), "{\"servers\":{\"x\":{}}}");
    assert_eq!(state(&f.e, "copilot"), "connected");
}

#[test]
fn plugin_keeps_old_entry_until_installed() {
    let f = fake("plug");
    let e = &f.e;
    let d = e.appdata.join("Claude");
    put_file(&e.exe.parent().unwrap().join(PLUGIN), b"zip");
    fs::create_dir_all(&d).unwrap();
    connect(e, "claude-desktop", true).unwrap();
    let cfg = d.join("claude_desktop_config.json");
    let with = fs::read(&cfg).unwrap();
    // 설치 창만 띄움 (시험 PC에서는 못 띄움) — 있던 연결은 그대로
    let _ = connect(e, "claude-desktop", false);
    assert_eq!(fs::read(&cfg).unwrap(), with);
    put_file(&d.join("Claude Extensions/local.pas/manifest.json"), b"{\"name\":\"pas-portfolio\",\"version\":\"2.6.22\"}");
    assert_eq!(state(e, "claude-desktop"), "double");
    connect(e, "claude-desktop", false).unwrap();
    assert!(!cfg.exists(), "우리가 만든 파일은 풀면 없어짐");
    assert_eq!(state(e, "claude-desktop"), "connected");
}

#[test]
fn newer_installed_program_is_not_replaced_and_old_is_renamed() {
    let f = fake("exe");
    put_file(&f.e.installed(), b"an older build");
    ensure_exe(&f.e).unwrap();
    assert_eq!(fs::read(f.e.installed()).unwrap(), b"fake pas program");
    let kept: Vec<_> = files(&f.e.pas_home()).into_iter().filter(|p| p.to_string_lossy().contains("pas_전판_")).collect();
    assert_eq!(fs::read(&kept[0]).unwrap(), b"an older build");
}
