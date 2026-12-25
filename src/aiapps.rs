//! AI 연결 — 이 PC의 AI 앱 설정에 MCP 서버 「pas」를 넣고 빼기. `pas 설치`와 편집 화면의 「AI 연결」 창이 함께 씀.
//! 지키는 것: 우리 항목 말고는 한 글자도 안 바꿈 · 이름만 같은 남의 연결은 덮지도 지우지도 실행하지도 않음 ·
//! 고치기 전 사본(덮지 않음) · 임시 파일에 쓰고 바꿔치기 · 연결 직후 풀면 원본과 바이트까지 같음.
use crate::{jsonedit, tomledit};
use md5::{Digest, Md5};
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// 화면 · 설치가 같은 때에 같은 파일을 고치지 않게
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
const PLUGIN: &str = "PAS_포트폴리오.mcpb";
const UNCHANGED: &str = "파일은 바꾸지 않았습니다.";

/// 이 PC의 자리들 (시험은 가짜 홈으로 채움)
#[derive(Clone, Debug, Default)]
pub struct Env {
    pub home: PathBuf,
    pub appdata: PathBuf,
    pub local: PathBuf,
    pub codex_home: Option<PathBuf>,
    pub claude_dir: Option<PathBuf>,
    pub grok_home: Option<PathBuf>,
    pub copilot_home: Option<PathBuf>,
    /// 포트폴리오 폴더 (90_버전별 설치파일에서 pas · 플러그인을 찾을 때)
    pub root: Option<PathBuf>,
    /// 지금 실행 중인 프로그램
    pub exe: PathBuf,
    /// "PAS v2.6.22"
    pub ver: String,
}

impl Env {
    pub fn real(ver: &str, root: Option<PathBuf>) -> Env {
        let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        let home = var("USERPROFILE").or_else(|| var("HOME")).unwrap_or_else(|| PathBuf::from("."));
        Env {
            appdata: var("APPDATA").unwrap_or_else(|| home.join(".config")),
            local: var("LOCALAPPDATA").unwrap_or_else(|| home.join(".local").join("share")),
            codex_home: var("CODEX_HOME"),
            claude_dir: var("CLAUDE_CONFIG_DIR"),
            grok_home: var("GROK_HOME"),
            copilot_home: var("COPILOT_HOME"),
            root: root.or_else(crate::web::remembered_root),
            exe: std::env::current_exe().unwrap_or_default(),
            ver: ver.to_string(),
            home,
        }
    }
    pub fn pas_home(&self) -> PathBuf { self.local.join("PAS") }
    pub fn installed(&self) -> PathBuf { self.pas_home().join(exe_name()) }
    fn shelf(&self) -> Option<PathBuf> {
        let v = ver_text(&self.ver)?;
        Some(self.root.as_ref()?.join("90_버전별 설치파일").join("PAS").join(v))
    }
    /// 설치할 pas 프로그램: 지금 것 → 옆에 있는 것 → 90 폴더
    fn source(&self) -> Option<PathBuf> {
        let me = self.exe.file_stem().map(|s| s.to_string_lossy().eq_ignore_ascii_case("pas")).unwrap_or(false);
        [me.then(|| self.exe.clone()), self.exe.parent().map(|d| d.join(exe_name())), self.shelf().map(|d| d.join(exe_name()))]
            .into_iter().flatten().find(|p| p.is_file())
    }
    fn plugin_file(&self) -> Option<PathBuf> {
        [self.exe.parent().map(|d| d.join(PLUGIN)), self.shelf().map(|d| d.join(PLUGIN))].into_iter().flatten().find(|p| p.is_file())
    }
}

pub fn exe_name() -> &'static str { if cfg!(windows) { "pas.exe" } else { "pas" } }
fn stamp() -> String { chrono::Local::now().format("%Y%m%d-%H%M%S").to_string() }
fn ver_text(s: &str) -> Option<String> {
    s.split_whitespace().find(|w| w.starts_with('v') && w[1..].starts_with(|c: char| c.is_ascii_digit())).map(String::from)
}
fn ver_num(s: &str) -> Option<Vec<u32>> { ver_text(s)?[1..].split('.').map(|x| x.parse().ok()).collect() }

// ───────────────────────── 대상 표 ─────────────────────────
#[derive(Clone, Copy, PartialEq, Debug)]
enum Fmt { Json(&'static str), Toml }
#[derive(Clone, Debug)]
struct Place { path: PathBuf, fmt: Fmt, write: bool }
#[derive(Clone, Debug)]
struct Target { id: &'static str, name: &'static str, places: Vec<Place>, found: bool, manual: bool }

fn subdirs(d: &Path, pre: &[&str]) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(d).map(|rd| rd.flatten()
        .filter(|e| { let n = e.file_name().to_string_lossy().to_ascii_lowercase(); pre.iter().any(|p| n.starts_with(p)) })
        .map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    v.sort();
    v
}
/// Claude 데스크톱이 설정을 두는 폴더들 (있는 것만). 스토어판은 자기 꾸러미 안이나 Claude-Data 를 읽음
fn claude_dirs(e: &Env) -> Vec<PathBuf> {
    let data = e.local.join("Claude-Data");
    let mut v = subdirs(&data, &["claude_"]);
    if v.is_empty() && data.is_dir() { v.push(data); }
    for p in subdirs(&e.local.join("Packages"), &["claude_", "anthropicpbc.claude_"]) {
        let c = p.join("LocalCache").join("Roaming").join("Claude");
        if c.is_dir() { v.push(c); }
    }
    let a = e.appdata.join("Claude");
    if a.is_dir() { v.push(a); }
    v
}
fn targets(e: &Env) -> Vec<Target> {
    let h = &e.home;
    let t = |id, name, places: Vec<Place>, found| Target { id, name, places, found, manual: false };
    let pl = |path: PathBuf, fmt, write| Place { path, fmt, write };
    let mcp = Fmt::Json("mcpServers");
    let one = |p: PathBuf, fmt| vec![Place { path: p, fmt, write: true }];
    let mut v = vec![];
    let dirs = claude_dirs(e);
    v.push(t("claude-desktop", "Claude 데스크톱", dirs.iter().map(|d| pl(d.join("claude_desktop_config.json"), mcp, true)).collect(), !dirs.is_empty()));
    let cc = e.claude_dir.clone().unwrap_or_else(|| h.clone()).join(".claude.json");
    v.push(t("claude-code", "Claude Code", one(cc.clone(), mcp), cc.is_file()));
    let gem = h.join(".gemini");
    let (agc, agl) = (gem.join("config"), gem.join("antigravity"));
    let ag_old = agl.join("mcp_config.json");
    v.push(t("antigravity", "Antigravity", vec![pl(agc.join("mcp_config.json"), mcp, true), pl(ag_old.clone(), mcp, ag_old.is_file())], agc.is_dir() || agl.is_dir()));
    let gs = gem.join("settings.json");
    v.push(t("gemini", "Gemini CLI", one(gs.clone(), mcp), gs.is_file() || (gem.is_dir() && !agc.is_dir() && !agl.is_dir())));
    for (id, name, over, dot) in [("codex", "ChatGPT 데스크톱 · Codex", &e.codex_home, ".codex"), ("grok", "Grok", &e.grok_home, ".grok")] {
        let d = over.clone().unwrap_or_else(|| h.join(dot));
        v.push(t(id, name, one(d.join("config.toml"), Fmt::Toml), d.is_dir()));
    }
    let cp = e.copilot_home.clone().unwrap_or_else(|| h.join(".copilot"));
    let code = e.appdata.join("Code").join("User");
    v.push(t("copilot", "VS Code (Copilot)", vec![pl(cp.join("mcp-config.json"), mcp, true), pl(code.join("mcp.json"), Fmt::Json("servers"), false)], cp.is_dir() || code.is_dir()));
    for (id, name, d, f) in [("cursor", "Cursor", h.join(".cursor"), "mcp.json"), ("lmstudio", "LM Studio", h.join(".lmstudio"), "mcp.json"), ("windsurf", "Windsurf", h.join(".codeium").join("windsurf"), "mcp_config.json")] {
        v.push(t(id, name, one(d.join(f), mcp), d.is_dir()));
    }
    for (id, name, found) in [("jan", "Jan", e.appdata.join("Jan").is_dir()), ("goose", "Goose", e.appdata.join("Block").join("goose").is_dir()), ("ollama", "Ollama", h.join(".ollama").is_dir()), ("openwebui", "Open WebUI", false)] {
        v.push(Target { id, name, places: vec![], found, manual: true });
    }
    v
}

// ───────────────────────── 항목 읽기 ─────────────────────────
#[derive(Clone, Debug, Default)]
struct Entry { cmd: String, args: Vec<String>, disabled: bool }

/// (글, 쓸 때 되돌릴 인코딩)
#[derive(Clone, Copy, PartialEq, Debug)]
enum Enc { Utf8, Bom, U16Le, U16Be }
fn decode(b: &[u8]) -> Result<(String, Enc), String> {
    let no = || "설정 파일의 글자 방식(UTF-8 아님)을 읽을 수 없습니다".to_string();
    let wide = |r: &[u8], le: bool| -> Result<String, String> {
        if r.len() % 2 != 0 { return Err(no()); }
        let u: Vec<u16> = r.chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        String::from_utf16(&u).map_err(|_| no())
    };
    Ok(match b {
        [0xef, 0xbb, 0xbf, r @ ..] => (String::from_utf8(r.to_vec()).map_err(|_| no())?, Enc::Bom),
        [0xff, 0xfe, r @ ..] => (wide(r, true)?, Enc::U16Le),
        [0xfe, 0xff, r @ ..] => (wide(r, false)?, Enc::U16Be),
        _ => (String::from_utf8(b.to_vec()).map_err(|_| no())?, Enc::Utf8),
    })
}
fn encode(s: &str, e: Enc) -> Vec<u8> {
    match e {
        Enc::Utf8 => s.as_bytes().to_vec(),
        Enc::Bom => [&[0xef, 0xbb, 0xbf][..], s.as_bytes()].concat(),
        Enc::U16Le => [0xff, 0xfe].into_iter().chain(s.encode_utf16().flat_map(u16::to_le_bytes)).collect(),
        Enc::U16Be => [0xfe, 0xff].into_iter().chain(s.encode_utf16().flat_map(u16::to_be_bytes)).collect(),
    }
}
/// 빈 JSON 파일은 {} 로 보고 시작
fn base(text: &str, fmt: Fmt) -> String { if fmt != Fmt::Toml && text.trim().is_empty() { "{}\n".into() } else { text.to_string() } }

fn entry_in(text: &str, fmt: Fmt) -> Result<Option<Entry>, String> {
    match fmt {
        Fmt::Toml => Ok(tomledit::get(text)?.map(|(cmd, args, disabled)| Entry { cmd, args, disabled })),
        Fmt::Json(key) => Ok(jsonedit::get(&base(text, fmt), &[key, "pas"])?.map(|v| Entry {
            cmd: v["command"].as_str().unwrap_or("").to_string(),
            args: v["args"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
            disabled: v["disabled"] == json!(true) || v["enabled"] == json!(false),
        })),
    }
}
fn read_entry(p: &Place) -> Result<Option<Entry>, String> {
    match fs::read(&p.path) {
        Ok(b) => entry_in(&decode(&b)?.0, p.fmt),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("설정 파일을 읽지 못했습니다 ({})", e)),
    }
}
fn norm(s: &str) -> String { s.replace('\\', "/").to_lowercase() }
/// 우리가 넣은 것인가: pas 라는 프로그램을 「mcp」로 부르고, PAS 가 두는 자리에 있음
fn ours(e: &Env, x: &Entry) -> bool {
    let c = norm(&x.cmd);
    let (dir, file) = c.rsplit_once('/').unwrap_or(("", &c));
    (file == "pas" || file == "pas.exe")
        && x.args.first().map(|a| a == "mcp").unwrap_or(false)
        && (dir.is_empty()
            || c.starts_with(&format!("{}/", norm(&e.pas_home().to_string_lossy())))
            || dir.rsplit('/').next() == Some("pas")
            || c.contains("/90_버전별 설치파일/")
            || c.contains("/claude extensions/"))
}

// ───────────────────────── 파일 고치기 ─────────────────────────
fn md5_hex(b: &[u8]) -> String { format!("{:x}", Md5::digest(b)) }

/// 덮지 않는 사본: <이름>.<시각>.bak, 있으면 _2, _3…
fn backup(p: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let t = stamp();
    for i in 1..1000 {
        let b = p.with_file_name(if i == 1 { format!("{name}.{t}.bak") } else { format!("{name}.{t}_{i}.bak") });
        match fs::OpenOptions::new().write(true).create_new(true).open(&b) {
            Ok(mut f) => {
                // 설정에 열쇠 값이 들어 있을 수 있어 원본과 같은 권한으로
                if let Ok(m) = fs::metadata(p) { let _ = f.set_permissions(m.permissions()); }
                return f.write_all(bytes).and_then(|_| f.sync_all()).map(|_| b.clone()).map_err(|e| { let _ = fs::remove_file(&b); format!("사본을 만들지 못했습니다 ({})", e) });
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("사본을 만들지 못했습니다 ({})", e)),
        }
    }
    Err("사본을 만들지 못했습니다".into())
}
/// 임시 파일에 다 쓴 뒤 바꿔치기 — 중간에 멈춰도 원본이 반만 남지 않음
fn replace_file(p: &Path, bytes: &[u8]) -> Result<(), String> {
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let tmp = p.with_file_name(format!(".{name}.pas-tmp-{}", std::process::id()));
    let _ = fs::remove_file(&tmp);
    let r = (|| -> std::io::Result<()> {
        let mut o = fs::OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        { use std::os::unix::fs::OpenOptionsExt; o.mode(0o600); }
        let mut f = o.open(&tmp)?;
        f.write_all(bytes)?;
        if let Ok(m) = fs::metadata(p) { f.set_permissions(m.permissions())?; }
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, p)
    })();
    r.map_err(|e| { let _ = fs::remove_file(&tmp); format!("설정 파일을 쓰지 못했습니다 ({})", e) })
}
/// 링크면 실제 파일을 고침 (링크가 보통 파일로 바뀌지 않게)
fn real(p: &Path) -> PathBuf { fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()) }
fn writable(p: &Path) -> Result<(), String> {
    if fs::metadata(p).map(|m| m.permissions().readonly()).unwrap_or(false) { return Err("설정 파일이 읽기 전용입니다".into()); }
    Ok(())
}

// ───────────────────────── 연결 기록 (풀 때 원본 그대로 돌려놓기) ─────────────────────────
fn record_file(e: &Env) -> PathBuf { e.pas_home().join("연결기록.json") }
fn records(e: &Env) -> Value { fs::read(record_file(e)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(Value::is_object).unwrap_or_else(|| json!({})) }
fn set_record(e: &Env, p: &Path, r: Option<Value>) {
    let mut m = records(e);
    let Some(o) = m.as_object_mut() else { return };
    let k = p.to_string_lossy().to_string();
    match r { Some(r) => { o.insert(k, r); } None => { if o.shift_remove(&k).is_none() { return; } } }
    let _ = fs::create_dir_all(e.pas_home());
    let _ = replace_file(&record_file(e), serde_json::to_string_pretty(&m).unwrap_or_default().as_bytes());
}

/// 우리 항목을 뺀 내용이 같은가
fn same_rest(a: &str, b: &str, fmt: Fmt) -> bool {
    let c = |s: &str| match fmt { Fmt::Toml => tomledit::canon(s), Fmt::Json(k) => jsonedit::canon(&base(s, fmt), &[k, "pas"]) };
    matches!((c(a), c(b)), (Ok(x), Ok(y)) if x == y)
}

/// 한 파일에 항목을 넣거나 우리 command 를 고침. 돌려줌: 바꿨는가
fn put(e: &Env, id: &str, p: &Place, cmd: &str) -> Result<bool, String> {
    for _ in 0..3 {
        let path = real(&p.path);
        let old = match fs::read(&path) { Ok(b) => Some(b), Err(x) if x.kind() == std::io::ErrorKind::NotFound => None, Err(x) => return Err(format!("설정 파일을 읽지 못했습니다 ({})", x)) };
        let (text, enc) = match &old { Some(b) => decode(b)?, None => (String::new(), Enc::Utf8) };
        let had = entry_in(&text, p.fmt)?;
        if let Some(x) = &had {
            if !ours(e, x) { return Err("같은 이름(pas)의 다른 연결이 있어 건드리지 않았습니다".into()); }
            if x.cmd == cmd { return Ok(false); }
        }
        let new = match p.fmt {
            Fmt::Toml => tomledit::set(&text, cmd)?,
            Fmt::Json(key) => {
                let b = base(&text, p.fmt);
                if had.is_some() { jsonedit::set(&b, &[key, "pas", "command"], &json!(cmd))? } else { jsonedit::set(&b, &[key, "pas"], &entry_value(id, cmd))? }
            }
        };
        if !same_rest(&text, &new, p.fmt) || entry_in(&new, p.fmt)?.map(|x| x.cmd) != Some(cmd.to_string()) {
            return Err("이 설정 파일은 자동으로 고칠 수 없습니다. 「넣을 글 복사」로 직접 넣어 주세요".into());
        }
        let made = matches!(p.fmt, Fmt::Json(k) if jsonedit::get(&base(&text, p.fmt), &[k])?.is_none());
        let bytes = encode(&new, enc);
        let bak = match &old { Some(b) => { writable(&path)?; Some(backup(&path, b)?) } None => { if let Some(d) = path.parent() { fs::create_dir_all(d).map_err(|x| format!("폴더를 만들지 못했습니다 ({})", x))?; } None } };
        if fs::read(&path).ok() != old { continue; } // 그 사이에 앱이 고침 → 처음부터
        replace_file(&path, &bytes)?;
        let prev = records(e)[&path.to_string_lossy().to_string()].clone();
        let untouched = old.as_ref().map(|b| prev["after"] == json!(md5_hex(b))).unwrap_or(false);
        let rec = if had.is_none() {
            Some(json!({"after": md5_hex(&bytes), "backup": bak.as_ref().and_then(|b| b.file_name()).map(|n| n.to_string_lossy().to_string()), "created": old.is_none(), "made": made}))
        } else if prev.is_object() {
            // 버전 고치기: 우리가 쓴 뒤 그대로였으면 처음 원본을 계속 기억, 누가 고쳤으면 원본 되돌리기는 안 함
            let mut r = prev.clone();
            r["after"] = json!(md5_hex(&bytes));
            if !untouched { r["backup"] = Value::Null; r["created"] = json!(false); }
            Some(r)
        } else { None };
        set_record(e, &path, rec);
        return Ok(true);
    }
    Err("다른 프로그램이 설정 파일을 계속 고치고 있습니다. 그 앱을 끄고 다시 해 주세요".into())
}

/// 한 파일에서 우리 항목을 뺌. 돌려줌: 바꿨는가
fn take(e: &Env, p: &Place) -> Result<bool, String> {
    for _ in 0..3 {
        let path = real(&p.path);
        let old = match fs::read(&path) { Ok(b) => b, Err(x) if x.kind() == std::io::ErrorKind::NotFound => return Ok(false), Err(x) => return Err(format!("설정 파일을 읽지 못했습니다 ({})", x)) };
        let (text, enc) = decode(&old)?;
        match entry_in(&text, p.fmt)? {
            None => return Ok(false),
            Some(x) if !ours(e, &x) => return Ok(false),
            _ => {}
        }
        let rec = records(e)[&path.to_string_lossy().to_string()].clone();
        let untouched = rec["after"] == json!(md5_hex(&old));
        let mut new = text.clone();
        // 같은 이름이 두 번 적혀 있으면 우리 것인 동안 모두 뺌
        for _ in 0..8 {
            if !entry_in(&new, p.fmt)?.map(|x| ours(e, &x)).unwrap_or(false) { break; }
            new = match p.fmt {
                Fmt::Toml => tomledit::remove(&new)?,
                Fmt::Json(k) => jsonedit::remove(&new, &[k, "pas"])?,
            }.ok_or("이 설정 파일은 자동으로 고칠 수 없습니다")?;
        }
        if let Fmt::Json(k) = p.fmt {
            if rec["made"] == json!(true) && jsonedit::get(&new, &[k])? == Some(json!({})) { if let Some(n) = jsonedit::remove(&new, &[k])? { new = n; } }
        }
        if !same_rest(&text, &new, p.fmt) { return Err("이 설정 파일은 자동으로 고칠 수 없습니다. 직접 지워 주세요".into()); }
        writable(&path)?;
        // 우리가 쓴 뒤 아무도 안 고쳤으면 원본 바이트 그대로
        let orig = rec["backup"].as_str().filter(|_| untouched).and_then(|n| fs::read(path.with_file_name(n)).ok())
            .filter(|b| decode(b).map(|(t, _)| entry_in(&t, p.fmt).map(|x| x.is_none()).unwrap_or(false) && same_rest(&t, &new, p.fmt)).unwrap_or(false));
        backup(&path, &old)?;
        if fs::read(&path).ok().as_deref() != Some(&old[..]) { continue; }
        if untouched && rec["created"] == json!(true) {
            fs::remove_file(&path).map_err(|x| format!("설정 파일을 지우지 못했습니다 ({})", x))?;
        } else {
            replace_file(&path, &orig.unwrap_or_else(|| encode(&new, enc)))?;
        }
        set_record(e, &path, None);
        return Ok(true);
    }
    Err("다른 프로그램이 설정 파일을 계속 고치고 있습니다. 그 앱을 끄고 다시 해 주세요".into())
}

// ───────────────────────── 넣을 항목 · 글 ─────────────────────────
fn entry_value(id: &str, cmd: &str) -> Value {
    match id {
        "claude-code" => json!({"type": "stdio", "command": cmd, "args": ["mcp"], "env": {}}),
        "copilot" => json!({"type": "stdio", "command": cmd, "args": ["mcp"], "tools": ["*"]}),
        _ => json!({"command": cmd, "args": ["mcp"]}),
    }
}
/// 직접 넣는 분을 위한 글
pub fn snippet(e: &Env, id: &str) -> Result<String, String> {
    let t = targets(e).into_iter().find(|t| t.id == id).ok_or("모르는 프로그램입니다")?;
    let cmd = e.installed().to_string_lossy().to_string();
    let block = |v: Value| serde_json::to_string_pretty(&v).unwrap_or_default();
    Ok(match id {
        "codex" | "grok" => tomledit::set("", &cmd)?,
        "goose" => format!("extensions:\n  pas:\n    type: stdio\n    name: pas\n    cmd: '{}'\n    args: [mcp]\n    enabled: true\n    timeout: 300\n", cmd.replace('\'', "''")),
        "jan" => format!("Jan 설정 → MCP Servers → 더하기\n이름: pas\n명령: {cmd}\n인자: mcp\n"),
        "openwebui" => format!("Open WebUI 는 이런 연결을 바로 못 씁니다. 중계 프로그램(mcpo)이 필요합니다.\nmcpo --host 127.0.0.1 --port 8000 -- \"{cmd}\" mcp\n"),
        "ollama" => "Ollama 혼자서는 도구를 연결할 수 없습니다. LM Studio 나 Jan 을 쓰면 됩니다.\n".into(),
        _ => block(json!({ match t.places.first().map(|p| p.fmt) { Some(Fmt::Json(k)) => k, _ => "mcpServers" }: { "pas": entry_value(id, &cmd) } })),
    })
}

// ───────────────────────── 프로그램 ─────────────────────────
fn quiet(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c
}
/// 프로그램에게 버전 묻기 (5초)
fn exe_version(p: &Path) -> Option<String> {
    let mut c = quiet(Command::new(p).arg("--version")).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let t = Instant::now();
    loop {
        match c.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if t.elapsed() < Duration::from_secs(5) => std::thread::sleep(Duration::from_millis(20)),
            _ => { let _ = c.kill(); let _ = c.wait(); return None; }
        }
    }
    let mut s = String::new();
    std::io::Read::read_to_string(&mut std::io::Read::take(c.stdout.take()?, 4096), &mut s).ok()?;
    ver_text(&s)
}

/// %LOCALAPPDATA%\PAS 에 pas 프로그램을 둠 (더 새 것이 있으면 그대로)
pub fn ensure_exe(e: &Env) -> Result<PathBuf, String> {
    let dst = e.installed();
    let Some(src) = e.source() else {
        return if dst.is_file() { Ok(dst) } else { Err("PAS 프로그램(pas.exe)을 찾지 못했습니다. 설치파일 폴더의 pas 를 한 번 실행해 「설치」를 눌러 주세요".into()) };
    };
    fs::create_dir_all(e.pas_home()).map_err(|x| format!("{}: 폴더를 만들지 못했습니다 ({})", e.pas_home().display(), x))?;
    if dst.is_file() {
        if fs::canonicalize(&src).ok() == fs::canonicalize(&dst).ok() { return Ok(dst); }
        if fs::metadata(&src).map(|m| m.len()).ok() == fs::metadata(&dst).map(|m| m.len()).ok() && fs::read(&src).ok() == fs::read(&dst).ok() { return Ok(dst); }
        let have = exe_version(&dst).and_then(|v| ver_num(&v));
        if have.is_some() && have > ver_num(&e.ver) { return Ok(dst); }
    }
    let new = e.pas_home().join(format!("pas.새것-{}", std::process::id()));
    fs::copy(&src, &new).map_err(|x| { let _ = fs::remove_file(&new); format!("{}로 복사하지 못했습니다 ({})", dst.display(), x) })?;
    if dst.is_file() {
        // 켜져 있는 프로그램은 덮을 수 없지만 이름은 바꿀 수 있음
        let ext = if cfg!(windows) { ".exe" } else { "" };
        let old = (1..1000).map(|i| dst.with_file_name(format!("pas_전판_{}{}{}", stamp(), if i == 1 { String::new() } else { format!("_{i}") }, ext))).find(|p| !p.exists()).ok_or("옛 프로그램 이름을 정하지 못했습니다")?;
        fs::rename(&dst, &old).map_err(|x| { let _ = fs::remove_file(&new); format!("옛 프로그램을 옮기지 못했습니다 — AI 앱을 끄고 다시 해 주세요 ({})", x) })?;
    }
    fs::rename(&new, &dst).map_err(|x| format!("{}로 복사하지 못했습니다 ({})", dst.display(), x))?;
    Ok(dst)
}

/// Claude 데스크톱에 깔린 우리 플러그인의 버전
fn plugin_version(e: &Env) -> Option<String> {
    claude_dirs(e).iter().flat_map(|d| subdirs(&d.join("Claude Extensions"), &[""]))
        .filter_map(|d| serde_json::from_slice::<Value>(&fs::read(d.join("manifest.json")).ok()?).ok())
        .find(|m| m["name"] == "pas-portfolio")
        .map(|m| format!("v{}", m["version"].as_str().unwrap_or("?")))
}
fn open_plugin(p: &Path) -> Result<String, String> {
    if cfg!(windows) {
        let ok = quiet(Command::new("cmd").args(["/c", "start", ""]).arg(p)).status().map(|s| s.success()).unwrap_or(false);
        if ok { return Ok("Claude 창에 설치 화면이 뜹니다. 「설치」를 눌러 주세요".into()); }
    }
    Err(format!("설치 창을 열지 못했습니다. 이 파일을 두 번 눌러 주세요: {}", p.display()))
}

// ───────────────────────── 상태 ─────────────────────────
#[derive(Clone, Debug)]
pub struct App { pub id: &'static str, pub name: &'static str, pub state: &'static str, pub label: String, pub detail: String, pub file: String, pub can: Vec<&'static str>, pub note: String }

impl App {
    pub fn to_value(&self) -> Value { json!({"id": self.id, "name": self.name, "state": self.state, "label": self.label, "detail": self.detail, "file": self.file, "can": self.can, "note": self.note}) }
}

fn status(e: &Env, t: &Target, installed_ver: &Option<String>) -> App {
    let mut a = App { id: t.id, name: t.name, state: "none", label: "이 PC에 없음".into(), detail: String::new(), file: String::new(), can: vec!["copy"], note: String::new() };
    if t.manual {
        a.state = "manual";
        a.label = if t.found { "직접 넣기".into() } else { "직접 넣기 (이 PC에 없음)".into() };
        if t.id == "ollama" { a.note = "LM Studio 나 Jan 을 쓰면 됩니다".into(); }
        if t.id == "openwebui" { a.note = "중계 프로그램이 필요합니다".into(); }
        return a;
    }
    let main = t.places.iter().find(|p| p.write && p.path.is_file()).or_else(|| t.places.iter().find(|p| p.write));
    a.file = main.map(|p| p.path.to_string_lossy().to_string()).unwrap_or_default();
    let installed = e.installed().to_string_lossy().to_string();
    let (mut got, mut missing, mut foreign, mut old_place, mut disabled) = (vec![], 0, false, false, false);
    let mut bad = None;
    for p in &t.places {
        match read_entry(p) {
            Err(m) => if p.write { bad = Some(m); a.file = p.path.to_string_lossy().to_string(); },
            Ok(None) => if p.write { missing += 1; },
            Ok(Some(x)) => if !ours(e, &x) { if p.write { foreign = true; a.file = p.path.to_string_lossy().to_string(); } }
                else if !p.write { old_place = true; }
                else { disabled |= x.disabled; got.push(x); },
        }
    }
    let plugin = if t.id == "claude-desktop" { plugin_version(e) } else { None };
    let set = |a: &mut App, state, label: &str, can: &[&'static str]| { a.state = state; a.label = label.into(); a.can = can.to_vec(); };
    if let Some(m) = bad { set(&mut a, "unreadable", "설정 파일을 읽을 수 없음", &["copy"]); a.detail = m; return a; }
    if let Some(v) = plugin {
        a.detail = format!("플러그인 {v}");
        if !got.is_empty() { set(&mut a, "double", "두 번 연결됨", &["fix", "disconnect", "copy"]); a.note = "플러그인과 설정 파일에 함께 있습니다. 「고치기」를 누르면 플러그인만 남깁니다".into(); }
        else if ver_num(&v) < ver_num(&e.ver) && e.plugin_file().is_some() { set(&mut a, "old", "옛 버전", &["fix", "copy"]); }
        else { set(&mut a, "connected", "연결됨 (플러그인)", &["copy"]); a.note = "풀려면 Claude 설정의 「확장」에서 지워 주세요".into(); }
        return a;
    }
    if !got.is_empty() {
        let dead = got.iter().find(|x| x.cmd.contains(['/', '\\']) && !Path::new(&x.cmd).is_file());
        let elsewhere = got.iter().any(|x| norm(&x.cmd) != norm(&installed));
        let stale = matches!(installed_ver, Some(v) if ver_num(v) < ver_num(&e.ver));
        a.detail = got[0].cmd.clone();
        if disabled { set(&mut a, "disabled", "앱에서 꺼 둠", &["disconnect", "test", "copy"]); }
        else if dead.is_some() { set(&mut a, "broken", "고장: 프로그램 파일이 없음", &["fix", "disconnect", "copy"]); }
        else if stale { set(&mut a, "old", "옛 버전", &["fix", "disconnect", "test", "copy"]); }
        else if elsewhere { set(&mut a, "old", "다른 자리의 PAS에 연결됨", &["fix", "disconnect", "test", "copy"]); }
        else if missing > 0 && !foreign { set(&mut a, "partial", "일부만 연결됨", &["fix", "disconnect", "test", "copy"]); }
        else { set(&mut a, "connected", "연결됨", &["disconnect", "test", "copy"]); }
        return a;
    }
    if foreign { set(&mut a, "foreign", "같은 이름의 다른 연결이 있음", &["copy"]); a.note = "「pas」라는 이름을 다른 것이 쓰고 있어 건드리지 않습니다".into(); return a; }
    if old_place { set(&mut a, "old", "옛 자리에 연결됨", &["fix", "disconnect", "copy"]); return a; }
    if t.found {
        set(&mut a, "off", "안 됨", &["connect", "copy"]);
        if t.id == "claude-desktop" && e.plugin_file().is_some() { a.can = vec!["connect", "file", "copy"]; a.note = "「연결」은 플러그인 설치 창을 엽니다".into(); }
    }
    a
}

pub fn apps(e: &Env) -> Vec<App> {
    let v = if e.installed().is_file() { exe_version(&e.installed()) } else { None };
    targets(e).iter().map(|t| status(e, t, &v)).collect()
}
fn app(e: &Env, id: &str) -> Result<(Target, App), String> {
    let t = targets(e).into_iter().find(|t| t.id == id).ok_or("모르는 프로그램입니다")?;
    let v = if e.installed().is_file() { exe_version(&e.installed()) } else { None };
    let a = status(e, &t, &v);
    Ok((t, a))
}

// ───────────────────────── 할 일 ─────────────────────────
fn guard() -> std::sync::MutexGuard<'static, ()> { LOCK.lock().unwrap_or_else(|p| p.into_inner()) }

/// 연결 · 고치기. `file_only` = Claude 데스크톱도 플러그인 말고 설정 파일로
pub fn connect(e: &Env, id: &str, file_only: bool) -> Result<String, String> {
    let _g = guard();
    let (t, a) = app(e, id)?;
    if t.manual { return Err("이 프로그램은 「넣을 글 복사」로 직접 넣어 주세요".into()); }
    if !t.found { return Err(format!("{}: 이 PC에서 찾지 못했습니다. {UNCHANGED}", t.name)); }
    if a.state == "foreign" { return Err(format!("같은 이름(pas)의 다른 연결이 있습니다. {UNCHANGED}")); }
    if a.state == "unreadable" { return Err(format!("{}. {UNCHANGED}", a.detail)); }
    if t.id == "claude-desktop" && !file_only {
        let have = plugin_version(e);
        let current = have.as_ref().map(|v| ver_num(v) >= ver_num(&e.ver)).unwrap_or(false);
        if current {
            let mut done = false;
            for p in &t.places { done |= take(e, p).map_err(|m| format!("{m}. {}", if done { "일부만 고쳤습니다." } else { UNCHANGED }))?; }
            return Ok("플러그인으로 연결되어 있습니다".into());
        }
        // 설치 창에서 「설치」를 누른 것을 확인하기 전에는 있던 연결을 걷지 않음
        if let Some(pl) = e.plugin_file() { return open_plugin(&pl); }
        if have.is_some() { return Err("새 플러그인 파일을 찾지 못했습니다".into()); }
    }
    let exe = ensure_exe(e)?;
    let cmd = exe.to_string_lossy().to_string();
    let mut changed = false;
    for p in t.places.iter().filter(|p| p.write) { changed |= put(e, t.id, p, &cmd).map_err(|m| format!("{m}. {}", if changed { "일부 자리만 연결했습니다." } else { UNCHANGED }))?; }
    // 옛 자리의 우리 항목은 새 자리에 넣은 뒤 걷음
    for p in t.places.iter().filter(|p| !p.write) { changed |= take(e, p).unwrap_or(false); }
    Ok(if changed { format!("연결했습니다. {}를 완전히 껐다 다시 켜면 보입니다.", t.name) } else { "이미 등록됨".into() })
}

pub fn disconnect(e: &Env, id: &str) -> Result<String, String> {
    let _g = guard();
    let (t, _) = app(e, id)?;
    let mut changed = false;
    for p in &t.places {
        match take(e, p) {
            Ok(c) => changed |= c,
            // 안 쓰는 자리의 읽지 못하는 파일은 우리와 상관없음
            Err(m) => if p.write { return Err(format!("{m}. {}", if changed { "일부만 풀었습니다." } else { UNCHANGED })); },
        }
    }
    let plugin = id == "claude-desktop" && plugin_version(e).is_some();
    Ok(match (changed, plugin) {
        (_, true) => "플러그인은 Claude 설정의 「확장」에서 지워 주세요".into(),
        (true, _) => format!("풀었습니다. {}를 껐다 다시 켜면 사라집니다.", t.name),
        _ => "연결된 것이 없어 그대로 두었습니다".into(),
    })
}

/// 설정에 적힌 그대로 켜서 말을 걸어 봄 (우리 것만 · 읽기만 · 10초)
pub fn test(e: &Env, id: &str) -> Result<String, String> {
    let t = targets(e).into_iter().find(|t| t.id == id).ok_or("모르는 프로그램입니다")?;
    let found = t.places.iter().find_map(|p| read_entry(p).ok().flatten().filter(|x| ours(e, x)));
    let (cmd, args) = match found {
        Some(x) => (x.cmd, x.args),
        None if id == "claude-desktop" && plugin_version(e).is_some() => return Err("플러그인 연결은 Claude 창에서 확인해 주세요".into()),
        None => return Err("연결된 것이 없습니다".into()),
    };
    handshake(Path::new(&cmd), &args, Duration::from_secs(10))
}
pub fn handshake(cmd: &Path, args: &[String], limit: Duration) -> Result<String, String> {
    let start = Instant::now();
    let mut c = quiet(Command::new(cmd).args(args)).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|x| format!("프로그램을 켜지 못했습니다 ({x})"))?;
    let (mut input, out) = (c.stdin.take(), c.stdout.take());
    let (tx, rx) = std::sync::mpsc::channel::<Value>();
    if let Some(out) = out {
        std::thread::spawn(move || { for l in BufReader::new(out).lines().map_while(Result::ok) { if let Ok(v) = serde_json::from_str::<Value>(&l) { if tx.send(v).is_err() { break; } } } });
    }
    let asks = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "pas-check", "version": "1"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "list_commands", "arguments": {}}}),
    ];
    if let Some(i) = input.as_mut() { for a in &asks { if writeln!(i, "{a}").is_err() { break; } } let _ = i.flush(); }
    let (mut tools, mut called) = (None, false);
    while tools.is_none() || !called {
        let Some(left) = limit.checked_sub(start.elapsed()) else { break };
        let Ok(v) = rx.recv_timeout(left) else { break };
        if v["id"] == 2 { tools = v["result"]["tools"].as_array().map(|a| a.len()); }
        if v["id"] == 3 { called = v.get("result").is_some() && v["result"]["isError"] != true; }
    }
    drop(input);
    let _ = c.kill();
    let _ = c.wait();
    match tools {
        Some(n) if called => Ok(format!("도구 {n}개가 응답했습니다 ({:.1}초)", start.elapsed().as_secs_f32())),
        _ => Err("프로그램이 제대로 답하지 않았습니다".into()),
    }
}

/// 「모두 연결」에서 바꾸게 될 것
pub fn pending(a: &App) -> bool { a.can.contains(&"connect") || a.can.contains(&"fix") }

/// 편집 화면(허브)의 /api/ai/* — 화면은 앱 id 만 보냄. 길과 명령은 여기서 정함
pub fn api(e: &Env, method: &str, what: &str, id: &str) -> Option<Value> {
    let done = |r: Result<String, String>| match r { Ok(m) => json!({"ok": true, "msg": m}), Err(m) => json!({"ok": false, "msg": m}) };
    Some(match (method, what) {
        ("GET", "list") => json!({"ok": true, "version": ver_text(&e.ver), "apps": apps(e).iter().map(App::to_value).collect::<Vec<_>>()}),
        ("GET", "snippet") => done(snippet(e, id)),
        ("POST", "connect") => done(connect(e, id, false)),
        ("POST", "file") => done(connect(e, id, true)),
        ("POST", "disconnect") => done(disconnect(e, id)),
        ("POST", "test") => done(test(e, id)),
        _ => return None,
    })
}

#[cfg(test)]
#[path = "aiapps_test.rs"]
mod tests;
