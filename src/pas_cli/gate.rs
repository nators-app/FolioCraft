//! AI 연결 · 명령줄의 문지기 (v2.6.22)
//! ① 쓸 수 있는 자리: 포트폴리오 폴더와 작가님이 준 폴더 안만 (문서 속 글에 속은 AI가 엉뚱한 파일을 읽거나 덮지 못하게)
//! ② 저장: 잠금 파일 안에서 읽기 → 고치기 → 쓰기, 쓰기 직전에 파일이 그대로인지 다시 봄 (두 곳에서 동시에 고쳐도 먼저 한 일이 사라지지 않게)
//! ③ 연결 규격 두 가지(initialize 방식 · 2026-07-28의 요청마다 _meta 방식)를 함께 받음
use pas_core::PasDoc;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

// ───────────────────────── ① 자리 ─────────────────────────
/// 작가님이 `pas mcp --허락 "<폴더>;<폴더>"` 로 더 준 폴더
pub static MORE: std::sync::OnceLock<Vec<PathBuf>> = std::sync::OnceLock::new();
/// 켤 때 한 번 정함 (AI가 부르는 도중에 넓어지지 않게)
static ROOTS: std::sync::OnceLock<Vec<PathBuf>> = std::sync::OnceLock::new();
fn roots() -> &'static Vec<PathBuf> {
    ROOTS.get_or_init(|| {
        let mut v = crate::portfolio_roots();
        v.extend(MORE.get().cloned().unwrap_or_default());
        v.extend(pas_tools::web::saved_dir()); // 작가님이 「폴더 바꾸기」로 고른 문서 폴더
        let m = crate::remembered();
        for k in ["작업소스", "자료소스"] { if let Some(p) = m[k].as_str().filter(|s| !s.is_empty()) { v.push(PathBuf::from(p)); } }
        v.iter().filter_map(|p| p.canonicalize().ok()).collect()
    })
}
/// 서버를 켤 때 부름
pub fn fix_roots() { let _ = roots(); }
/// 바로 가기 · 「..」를 다 푼 실제 자리 (아직 없는 파일이면 있는 데까지 풀고 나머지를 붙임)
fn real(p: &Path) -> Option<PathBuf> {
    let mut rest = vec![];
    let mut at = p.to_path_buf();
    loop {
        if let Ok(c) = at.canonicalize() { return Some(rest.iter().rev().fold(c, |a, x: &std::ffi::OsString| a.join(x))); }
        match at.components().next_back() { Some(Component::Normal(n)) => rest.push(n.to_os_string()), _ => return None }
        if at.symlink_metadata().is_ok() { return None; } // 끊어진 바로 가기
        if !at.pop() { return None; }
        if at.as_os_str().is_empty() { at = PathBuf::from("."); }
    }
}
fn inside(p: &Path, roots: &[PathBuf]) -> bool { real(p).map(|r| roots.iter().any(|x| r.starts_with(x))).unwrap_or(false) }
/// AI가 준 자리를 써도 되는지
pub fn allow(p: &Path) -> Result<(), String> {
    if inside(p, roots()) { return Ok(()); }
    Err(format!("{}: AI가 쓸 수 있는 자리가 아닙니다 — 포트폴리오 폴더와 작가님이 준 폴더 안만 됩니다. 이 폴더가 필요하면 작가님이 PAS 화면에서 포트폴리오 폴더로 고르거나, 연결 설정에 `--허락 \"<폴더>\"` 를 더해야 합니다", p.display()))
}
/// 부름의 자리 값들을 한꺼번에 살핌 (상대 길은 작업 폴더 기준으로 바꿔 놓음)
pub fn args(root: Option<&Path>, a: &mut Value) -> Result<(), String> {
    for k in ["path", "folder", "image", "out", "png_dir", "source_folder", "work_folder", "preset_folder"] {
        let Some(s) = a[k].as_str().filter(|s| !s.is_empty()) else { continue };
        let p = PathBuf::from(s);
        let p = if p.is_absolute() { p } else { root.map(|r| r.join(&p)).unwrap_or(p) };
        allow(&p)?;
        a[k] = json!(p.to_string_lossy());
    }
    if let Some(o) = a["out"].as_str() { if !o.to_lowercase().ends_with(".pdf") { return Err("out은 .pdf 로 끝나는 파일 이름이어야 합니다".into()); } }
    // 쪽 그림은 이미 있는 그림 위에 쓰지 않고 새 폴더로
    if let Some(d) = a["png_dir"].as_str().map(PathBuf::from) {
        if std::fs::read_dir(&d).map(|mut r| r.next().is_some()).unwrap_or(false) { a["png_dir"] = json!(crate::fresh_path(d.join(format!("쪽그림_{}", crate::stamp()))).to_string_lossy()); }
    }
    Ok(())
}
/// 명령 하나 · 목록 · {"명령들": […]} 을 모두 목록으로 (제안 파일에는 늘 목록으로 적음)
pub fn list_of(v: &Value) -> Vec<Value> {
    match v { Value::Array(a) => a.clone(), Value::Object(o) => o.get("명령들").and_then(|x| x.as_array()).cloned().unwrap_or_else(|| vec![v.clone()]), _ => vec![] }
}
/// 명령이 새로 넣는 그림(「추가」)이 문서 폴더 안에 정말 있는지 — 없으면 제안을 만들기 전에 알림
pub fn new_pics(docp: &Path, cmds: &[Value]) -> Result<(), String> {
    let dir = docp.parent().unwrap_or(Path::new("."));
    let look = |sp: &Value| -> Result<(), String> {
        if sp["추가"].as_bool() != Some(true) { return Ok(()); }
        let f = sp["파일"].as_str().unwrap_or("").replace('\\', "/");
        if f.is_empty() || f.starts_with('/') || f.contains(':') || f.split('/').any(|x| x == "..") { return Err(format!("새 그림 「{}」: 문서 폴더 안의 상대 길로 적어 주세요 (예: 그림/이름.png)", f)); }
        let base = f.rsplit('/').next().unwrap_or(&f).to_string();
        for r in [f.clone(), format!("그림/{}", base), format!("추가그림/{}", base)] { if crate::join_rel(dir, &r).is_file() { return Ok(()); } }
        Err(format!("새 그림 「{}」이(가) 문서 폴더에 없습니다 — {} 에 먼저 넣어 주세요", f, dir.join("그림").display()))
    };
    for c in cmds {
        look(&c["그림"])?;
        for p in c["자료"]["칸"].as_array().into_iter().flatten() { look(&p["그림"])?; }
    }
    Ok(())
}

// ───────────────────────── ② 저장 ─────────────────────────
struct Hold { path: PathBuf, mark: String }
impl Drop for Hold { fn drop(&mut self) { if std::fs::read_to_string(&self.path).map(|t| t == self.mark).unwrap_or(false) { let _ = std::fs::remove_file(&self.path); } } }
const OLD: Duration = Duration::from_secs(30);
fn hold(p: &Path) -> Result<Hold, String> {
    let path = p.parent().unwrap_or(Path::new(".")).join(format!(".{}.잠금", crate::stem_of(p)));
    let nano = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let mark = format!("{}-{}", std::process::id(), nano());
    let t0 = Instant::now();
    loop {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => { let h = Hold { path: path.clone(), mark: mark.clone() }; return f.write_all(mark.as_bytes()).map(|_| h).map_err(|e| format!("{}: 쓰지 못했습니다 ({})", path.display(), e)); }
            // 윈도우는 지워지는 중인 파일에 「거절」을 돌려줄 때가 있어 함께 기다림
            Err(e) if matches!(e.kind(), std::io::ErrorKind::AlreadyExists | std::io::ErrorKind::PermissionDenied) => {
                let age = std::fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
                if age.map(|a| a > OLD).unwrap_or(false) { // 저장하다 꺼진 프로그램이 남긴 것
                    let away = path.with_extension(format!("잠금{}", nano()));
                    if std::fs::rename(&path, &away).is_ok() { let _ = std::fs::remove_file(&away); continue; }
                }
                if t0.elapsed() > Duration::from_secs(20) { return Err(if e.kind() == std::io::ErrorKind::PermissionDenied { format!("{}: 이 폴더에 쓸 수 없습니다 ({})", path.display(), e) } else { "다른 곳에서 이 문서를 저장하는 중입니다. 잠시 뒤 다시 해 주세요 (문서는 그대로입니다)".into() }); }
                std::thread::sleep(Duration::from_millis(40));
            }
            Err(e) => return Err(format!("{}: 쓰지 못했습니다 ({})", path.display(), e)),
        }
    }
}
/// 문서를 새로 읽어 고치고 새 버전으로 저장. 돌려줌: (고친 문서, 앞 판, f의 결과)
pub fn edit<T>(p: &Path, f: impl FnOnce(&mut PasDoc) -> Result<T, String>) -> Result<(PasDoc, PathBuf, T), String> {
    let _h = hold(p)?;
    let was = std::fs::read(p).map_err(|e| format!("{}: 읽지 못했습니다 ({})", p.display(), e))?;
    let mut d = crate::read_doc(p)?;
    let r = f(&mut d)?;
    // 잠금 파일을 모르는 프로그램이 그 사이 저장했을 수 있음
    if std::fs::read(p).map(|now| now != was).unwrap_or(true) { return Err("그 사이 다른 곳에서 이 문서를 저장했습니다. 덮지 않고 멈췄습니다 — 문서를 다시 읽고 해 주세요".into()); }
    let old = crate::save_new_version(p, &mut d)?;
    Ok((d, old, r))
}

// ───────────────────────── ③ 줄 읽기 · 규격 ─────────────────────────
/// 표준 입력을 한 줄씩. 글자가 깨진 줄도 끊지 않고 넘겨 「JSON 아님」으로 답하게
pub fn lines() -> impl Iterator<Item = String> {
    let mut r = std::io::stdin().lock();
    std::iter::from_fn(move || {
        let mut b = vec![];
        match r.read_until(b'\n', &mut b) { Ok(0) | Err(_) => None, Ok(_) => Some(String::from_utf8(b).unwrap_or("(글자가 깨진 줄)".into())) }
    })
}
pub const NEW: &str = "2026-07-28";
pub const OLDS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// 요청에 새 규격 표(_meta)가 있으면 그 판
fn asked(m: &Value) -> Option<&str> { m["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"].as_str() }
/// 새 규격 요청이면 연결한 앱 이름
pub fn client(m: &Value) -> Option<&str> { m["params"]["_meta"]["io.modelcontextprotocol/clientInfo"]["name"].as_str() }
/// 모르는 규격 판을 말한 요청은 받는 판 목록과 함께 거절
pub fn refuse(m: &Value) -> Option<Value> {
    let v = asked(m).filter(|v| *v != NEW)?;
    let mut all = vec![NEW]; all.extend(OLDS);
    Some(json!({"jsonrpc": "2.0", "id": m["id"], "error": {"code": -32022, "message": "Unsupported protocol version", "data": {"supported": all, "requested": v}}}))
}
/// 결과에 새 규격이 요구하는 표를 더함 (옛 방식 요청에는 아무것도 더하지 않음)
pub fn dress(m: &Value, r: &mut Value) {
    if asked(m).is_none() && m["method"] != "server/discover" { return; }
    r["resultType"] = json!("complete");
    if m["method"] == "tools/list" || m["method"] == "server/discover" { r["ttlMs"] = json!(3_600_000); r["cacheScope"] = json!("public"); }
}
/// server/discover 의 답 — initialize 의 답에서 같은 말을 옮김
pub fn discover(init: &Value) -> Value {
    json!({"supportedVersions": [NEW], "capabilities": {"tools": {}}, "instructions": init["instructions"], "_meta": {"io.modelcontextprotocol/serverInfo": init["serverInfo"]}})
}
/// 도구 하나가 망가진 문서에서 멈춰도 연결은 살림
pub fn safe<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|e| {
        let why = e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
        format!("이 일을 하다 멈췄습니다. 문서의 모양이 망가졌을 수 있습니다 — 다른 저장본으로 해 보세요 ({})", why.chars().take(160).collect::<String>())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("pas_gate_{}_{}", n, std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    #[test]
    fn only_inside() {
        let d = tmp("in"); std::fs::create_dir_all(d.join("가/나")).unwrap(); std::fs::create_dir_all(d.join("밖")).unwrap();
        let r = vec![d.join("가").canonicalize().unwrap()];
        assert!(inside(&d.join("가/나/새 문서.pas.json"), &r));
        assert!(inside(&d.join("가/없는폴더/x.pdf"), &r));
        assert!(!inside(&d.join("밖/x.pdf"), &r));
        assert!(!inside(&d.join("가/../밖/x.pdf"), &r));
        assert!(!inside(&d.join("가/없음/../../밖/x.pdf"), &r));
        assert!(!inside(&d.join("가나/x.pdf"), &r)); // 앞 글자만 같은 이웃 폴더
        #[cfg(unix)] { std::os::unix::fs::symlink(d.join("밖"), d.join("가/굴")).unwrap(); assert!(!inside(&d.join("가/굴/x.pdf"), &r)); }
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn both_edits_stay() {
        let d = tmp("ed"); let p = d.join("문서.pas.json");
        let f: Value = serde_json::from_str(include_str!("../../core/tests/fixtures/parity95.json")).unwrap();
        let doc = pas_core::doc::load_value(f["배치표"].clone(), "20261224-120000").unwrap().doc;
        std::fs::write(&p, doc.to_pretty()).unwrap();
        let hs: Vec<_> = (0..4).map(|t| { let p = p.clone(); std::thread::spawn(move || for i in 0..5 {
            edit(&p, |d| pas_core::cmd::apply(d, &json!({"명령": "인적사항.값", "키": format!("시험{}{}", t, i), "값": "있음"}), "CLI", "t").map(|_| ())).unwrap();
        }) }).collect();
        for h in hs { h.join().unwrap(); }
        let e = crate::read_doc(&p).unwrap();
        assert_eq!(e.version_no(), doc.version_no() + 20);
        assert_eq!((0..20).filter(|n| e.v["통합정보"]["인적사항"][format!("시험{}{}", n / 5, n % 5)] == "있음").count(), 20);
        // 잠금 파일을 모르는 프로그램이 사이에 저장하면 덮지 않음
        let r = edit(&p, |_| { std::fs::write(&p, "{}").unwrap(); Ok(()) });
        assert!(r.is_err()); assert_eq!(std::fs::read_to_string(&p).unwrap(), "{}");
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn two_eras() {
        let q = |v: &str| json!({"id": 1, "method": "tools/list", "params": {"_meta": {"io.modelcontextprotocol/protocolVersion": v}}});
        assert!(refuse(&q(NEW)).is_none());
        assert_eq!(refuse(&q("1900-01-01")).unwrap()["error"]["code"], -32022);
        assert!(refuse(&json!({"id": 1, "method": "tools/list"})).is_none());
        let mut r = json!({}); dress(&json!({"method": "tools/list"}), &mut r); assert_eq!(r, json!({}));
        dress(&q(NEW), &mut r); assert_eq!(r["resultType"], "complete");
    }
}
