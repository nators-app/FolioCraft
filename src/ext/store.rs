//! 바깥 프로그램 목록 — %LOCALAPPDATA%\PAS\바깥연결.json
//! 쓰는 곳은 PAS 화면(web.rs /api/ext/*) 하나. `pas mcp`(AI)는 읽기만 하고, AI 도구에는 이 파일을 고치는 길이 없음.
//! 읽을 수 없거나 모양이 다르면 「아무것도 켜지 않음」으로 봄.
use super::proc::Tool;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FILE: &str = "바깥연결.json";
/// 켠 도구: 켤 때의 지문 · 설명 · 입력 모양 (AI 에게 프로그램을 켜지 않고도 보여 줄 수 있게)
#[derive(Clone, Debug, PartialEq)]
pub struct Ok1 { pub mark: String, pub desc: String, pub schema: Value }
#[derive(Clone, Debug, PartialEq)]
pub struct Item { pub id: String, pub name: String, pub exe: PathBuf, pub args: Vec<String>, pub on: bool, pub secs: u64, pub allow: BTreeMap<String, Ok1> }

pub fn home() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(|| PathBuf::from(".")).join("PAS")
}
fn s(v: &Value) -> String { v.as_str().unwrap_or("").to_string() }
fn id_ok(i: &str) -> bool { !i.is_empty() && i.len() <= 40 && i.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') }

pub fn read(dir: &Path) -> Result<Vec<Item>, String> {
    let f = dir.join(FILE);
    let t = match std::fs::read_to_string(&f) { Ok(t) => t, Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]), Err(e) => return Err(e.to_string()) };
    let v: Value = serde_json::from_str(&t).map_err(|e| e.to_string())?;
    let l = v["연결"].as_array().ok_or("「연결」 목록이 없음")?;
    let mut out: Vec<Item> = vec![];
    for x in l {
        let id = s(&x["id"]);
        if !id_ok(&id) || out.iter().any(|o| o.id == id) { return Err(format!("잘못된 이름표 「{}」", id)); }
        let allow = x["허용"].as_object().map(|o| o.iter().map(|(k, a)| (k.clone(), Ok1 { mark: s(&a["지문"]), desc: s(&a["설명"]), schema: a["모양"].clone() })).collect()).unwrap_or_default();
        out.push(Item { id, name: s(&x["이름"]), exe: PathBuf::from(s(&x["실행"])), args: x["인자"].as_array().map(|a| a.iter().map(s).collect()).unwrap_or_default(), on: x["켬"] == true, secs: x["제한초"].as_u64().unwrap_or(120).clamp(5, 600), allow });
    }
    Ok(out)
}
/// 임시 파일에 다 쓴 뒤 이름을 바꿈 (쓰다 끊겨도 앞 파일이 남음)
pub fn write(dir: &Path, l: &[Item]) -> Result<(), String> {
    let v = json!({"버전": 1, "연결": l.iter().map(|i| json!({"id": i.id, "이름": i.name, "실행": i.exe.to_string_lossy(), "인자": i.args, "켬": i.on, "제한초": i.secs,
        "허용": i.allow.iter().map(|(k, a)| (k.clone(), json!({"지문": a.mark, "설명": a.desc, "모양": a.schema}))).collect::<serde_json::Map<_, _>>()})).collect::<Vec<_>>()});
    let e = |x: std::io::Error| format!("바깥 프로그램 목록을 저장하지 못했습니다: {}", x);
    std::fs::create_dir_all(dir).map_err(e)?;
    let tmp = dir.join(format!("{}.{}.쓰는중", FILE, std::process::id()));
    std::fs::write(&tmp, serde_json::to_string_pretty(&v).unwrap_or_default()).and_then(|_| std::fs::rename(&tmp, dir.join(FILE))).map_err(|x| { let _ = std::fs::remove_file(&tmp); e(x) })
}
/// 이름 → 겹치지 않는 이름표
pub fn new_id(l: &[Item], name: &str) -> String {
    let b: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let b: String = b.trim_matches('-').chars().take(30).collect();
    let b = if b.is_empty() { "app".to_string() } else { b };
    (1..).map(|n| if n == 1 { b.clone() } else { format!("{}-{}", b, n) }).find(|x| !l.iter().any(|i| &i.id == x)).unwrap_or(b)
}
/// 켤 수 있는 실행 파일인가: 절대 길의 진짜 실행 파일. 명령 창 · 스크립트 실행기는 안 됨 (인자로 아무 일이나 시킬 수 있음)
pub fn exe_ok(p: &Path) -> Result<(), String> {
    if !p.is_absolute() { return Err("실행 파일의 전체 경로를 적어 주세요 (예: C:\\Program Files\\…\\이름.exe)".into()); }
    let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ["bat", "cmd", "ps1", "vbs", "js", "wsf", "lnk", "com", "scr", "msi"].contains(&ext.as_str()) || (cfg!(windows) && ext != "exe") { return Err("실행 파일(exe)만 연결할 수 있습니다. bat · cmd · 바로 가기는 안 됩니다".into()); }
    let stem = p.file_stem().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ["cmd", "powershell", "pwsh", "wscript", "cscript", "mshta", "rundll32", "regsvr32", "bash", "sh", "wsl", "dash", "zsh", "conhost"].contains(&stem.as_str()) { return Err("명령 창 프로그램은 연결할 수 없습니다. 쓸 프로그램의 실행 파일을 바로 골라 주세요".into()); }
    if !p.is_file() { return Err(format!("실행 파일이 없습니다 ({})", p.display())); }
    Ok(())
}
pub fn ok_of(t: &Tool) -> Ok1 { Ok1 { mark: t.mark.clone(), desc: t.desc.clone(), schema: t.schema.clone() } }
