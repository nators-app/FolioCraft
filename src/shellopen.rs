//! 탐색기에서 누른 문서를 여는 길
//! - 켜져 있지 않으면: 그 문서로 켬 (포트폴리오 폴더 밖의 문서는 폴더로 가져와서)
//! - 켜져 있으면: 새로 띄우지 않고 켜진 본체에 파일 길을 넘김 → 화면이 저장 안 한 작업을 묻고 엶
//! 지키는 것: 넘기는 요청은 따로 만든 열쇠(이 계정만 읽는 파일)로만 · 웹 페이지가 부른 것(Origin이 있는 것)은 거절.
//!           화면은 파일 길을 말할 수 없고 본체가 준 번호로만 엶 → 화면이나 바깥 페이지가 아무 파일이나 읽는 길이 없음
use crate::{fsname, inst};
use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

const BIG: u64 = 512 * 1024 * 1024;
#[derive(Clone)]
struct Wait { id: String, path: PathBuf }
static KEY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
static LIST: Mutex<Vec<Wait>> = Mutex::new(Vec::new());
fn key() -> &'static str { KEY.get_or_init(crate::web::token) }
fn file(home: &Path, fp: &str) -> PathBuf { home.join("열기").join(format!("{}.json", fp)) }
fn list() -> std::sync::MutexGuard<'static, Vec<Wait>> { LIST.lock().unwrap_or_else(|e| e.into_inner()) }

/// 열 수 있는 파일인가 → 까닭
pub fn check(p: &Path) -> Result<(), String> {
    if !p.is_absolute() { return Err("파일의 전체 길이 아닙니다".into()); }
    if !fsname::has_ext(p, &[".folc", ".json", ".html", ".htm"]) { return Err(format!("「{}」은 PAS로 열 수 있는 파일이 아닙니다 (.folc · .pas.json · HTML)", nm(p))); }
    let m = fs::metadata(p).map_err(|e| fsname::why(&e, p))?;
    if !m.is_file() { return Err(format!("「{}」은 파일이 아닙니다", nm(p))); }
    if m.len() > BIG { return Err(format!("「{}」은 너무 큽니다", nm(p))); }
    Ok(())
}
fn nm(p: &Path) -> String { p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default() }
pub fn is_html(p: &Path) -> bool { fsname::has_ext(p, &[".html", ".htm"]) }

/// 본체가 켜질 때: 넘겨받을 자리와 열쇠를 이 계정의 폴더에 적음
pub fn announce(home: &Path, fp: &str, port: u16) {
    let f = file(home, fp);
    if let Some(d) = f.parent() { let _ = fs::create_dir_all(d); }
    let _ = fs::remove_file(&f);
    let mut o = fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    { use std::os::unix::fs::OpenOptionsExt; o.mode(0o600); }
    let _ = o.open(&f).and_then(|mut x| x.write_all(json!({"port": port, "열쇠": key()}).to_string().as_bytes()));
}
/// 둘째로 켜진 쪽: 켜진 본체에 넘김. 돌려줌 = 화면이 떠 있는가
pub fn send(home: &Path, fp: &str, port: u16, p: &Path) -> Result<bool, String> {
    let v: Value = fs::read_to_string(file(home, fp)).ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or("켜져 있는 PAS에 문서를 넘기지 못했습니다")?;
    if v["port"].as_u64() != Some(port as u64) { return Err("켜져 있는 PAS에 문서를 넘기지 못했습니다".into()); }
    let e = |_| "켜져 있는 PAS가 대답하지 않습니다".to_string();
    let mut s = TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_secs(2)).map_err(e)?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(20)));
    let b = json!({"길": p.to_string_lossy()}).to_string();
    s.write_all(format!("POST /api/shell-open HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-PAS-Shell: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", port, v["열쇠"].as_str().unwrap_or(""), b.len(), b).as_bytes()).map_err(e)?;
    let mut t = String::new();
    let _ = s.take(64 * 1024).read_to_string(&mut t);
    let j: Value = t.find('{').and_then(|i| t.get(i..)).and_then(|x| serde_json::from_str(x).ok()).unwrap_or(Value::Null);
    if j["ok"] == true { Ok(j["화면"] == true) } else { Err(j["까닭"].as_str().unwrap_or("켜져 있는 PAS에 문서를 넘기지 못했습니다").to_string()) }
}
/// 넘겨받은 요청이 맞는가 (몸을 읽기 전에)
pub fn allowed(method: &str, k: &str, origin: &str, site: &str, len: usize) -> bool { method == "POST" && origin.is_empty() && site.is_empty() && len <= 64 * 1024 && inst::same(k, key()) }
pub fn receive(body: &[u8]) -> Result<(), String> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "요청을 읽지 못했습니다".to_string())?;
    push(Path::new(v["길"].as_str().unwrap_or("")))
}
/// 열어 달라고 기다리는 문서에 더함 (같은 문서를 여러 번 누르면 하나만)
pub fn push(p: &Path) -> Result<(), String> {
    check(p)?;
    let mut l = list();
    l.retain(|w| w.path != p);
    l.push(Wait { id: crate::web::token(), path: p.into() });
    let over = l.len().saturating_sub(20);
    l.drain(..over);
    Ok(())
}
/// 화면이 부르는 것 (화면용 표를 확인한 뒤). 파일은 번호로만 가리킴
pub fn api(method: &str, what: &str, id: &str, exp: &Path) -> Result<Got, (u16, String)> {
    let one = || list().iter().find(|w| w.id == id).cloned().ok_or((404u16, "그 문서는 이미 열었거나 없습니다".to_string()));
    match (method, what) {
        ("GET", "") => Ok(Got::Json(Value::Array(list().iter().map(|w| json!({"번호": w.id, "이름": nm(&w.path), "폴더": w.path.parent().map(|d| d.to_string_lossy().trim_start_matches(r"\\?\").to_string()), "html": is_html(&w.path)})).collect()))),
        // HTML은 화면이 칸으로 바꾸므로 내용을 줌 (목록에 있는 그 파일만)
        ("GET", "/file") => { let w = one()?; if !is_html(&w.path) { return Err((400, "HTML이 아닙니다".into())); } check(&w.path).map_err(|e| (400u16, e))?; fs::read(&w.path).map(Got::Bytes).map_err(|e| (500, fsname::why(&e, &w.path))) }
        ("POST", "/take") => { let w = one()?; let (name, notes) = bring(exp, &w.path).map_err(|e| (400u16, e))?; list().retain(|x| x.id != id); Ok(Got::Json(json!({"이름": name, "알림": notes}))) }
        ("POST", "/drop") => { list().retain(|x| x.id != id); Ok(Got::Json(json!({"ok": true}))) }
        _ => Err((405, "모르는 일".into())),
    }
}
pub enum Got { Json(Value), Bytes(Vec<u8>) }

fn same_file(a: &Path, b: &[u8]) -> bool { fs::metadata(a).map(|m| m.len() == b.len() as u64).unwrap_or(false) && fs::read(a).map(|x| x == b).unwrap_or(false) }
/// 문서를 내보내기 폴더로 가져옴 (이미 거기 있으면 그대로). 원본은 읽기만, 폴더의 파일은 덮지 않음. 돌려줌 = (폴더 안 이름, 알릴 것)
pub fn bring(exp: &Path, p: &Path) -> Result<(String, Vec<String>), String> {
    check(p)?;
    let bytes = fs::read(p).map_err(|e| fsname::why(&e, p))?;
    let not = || format!("「{}」은 PAS 문서가 아니거나 깨졌습니다", nm(p));
    let mut v: Value = serde_json::from_slice(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes)).map_err(|_| not())?;
    let pas = v.get("PAS문서").is_some();
    let plan = if pas { v["배치표"].clone() } else { v.clone() };
    if !plan["쪽"].is_array() { return Err(not()); }
    let from = p.parent().unwrap_or(Path::new("")).to_path_buf();
    let real = |x: &Path| fs::canonicalize(x).unwrap_or_else(|_| x.to_path_buf());
    if real(&from) == real(exp) { return Ok((nm(p), vec![])); }
    // 문서가 쓰는 추가 그림: 문서 폴더 안의 그림 파일만 따라감
    let mut rels: Vec<(String, String)> = v["그림"].as_object().map(|o| o.iter().map(|(k, x)| (k.clone(), x.as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
    for r in pas_core::doc::added_image_paths(&plan) { if !rels.iter().any(|x| x.0 == r) { rels.push((r.clone(), r)); } }
    let (mut miss, mut changed) = (0, false);
    for (key, rel) in rels {
        if rel.is_empty() || !fsname::has_ext(Path::new(&rel), &[".jpg", ".jpeg", ".png", ".webp", ".gif", ".bmp", ".svg", ".tif", ".tiff", ".jfif", ".pdf"]) { continue; }
        let (Some(a), Some(b)) = (crate::web::safe_join(&from, &rel), crate::web::safe_join(exp, &rel)) else { miss += 1; continue };
        if !real(&a).starts_with(real(&from)) { miss += 1; continue; }
        let Ok(data) = fs::read(&a) else { miss += 1; continue };
        if same_file(&b, &data) { continue; }
        let dir = b.parent().unwrap_or(exp);
        fs::create_dir_all(dir).map_err(|e| fsname::why(&e, dir))?;
        if !b.exists() { inst::write_atomic(&b, &data).map_err(|e| fsname::why(&e, &b))?; continue; }
        // 같은 이름의 다른 그림이 있음: PAS 문서면 새 이름으로 넣고 그 이름을 적음
        if !pas { miss += 1; continue; }
        let ext = b.extension().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        let st = b.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        let Some(c) = (2..10_000).map(|i| dir.join(format!("{}-{}.{}", st, i, ext))).find(|c| !c.exists() || same_file(c, &data)) else { miss += 1; continue };
        if !c.exists() { inst::write_atomic(&c, &data).map_err(|e| fsname::why(&e, &c))?; }
        let new = match rel.rsplit_once('/') { Some((d, _)) => format!("{}/{}", d, nm(&c)), None => nm(&c) };
        if !v["그림"].is_object() { v["그림"] = json!({}); }
        v["그림"][&key] = json!(new);
        changed = true;
    }
    let out = if changed { v.to_string().into_bytes() } else { bytes };
    let n = nm(p);
    let mut to = exp.join(&n);
    if !same_file(&to, &out) {
        if to.exists() {
            let e = pas_core::docname::ext_of(&n).map(|e| &e[1..]).unwrap_or("json");
            let now = chrono::Local::now().format("%Y%m%d-%H%M%S");
            let mut st = fsname::stem(p);
            if let Some(i) = st.rfind('_') { let t = &st[i + 1..]; if t.len() == 15 && t.chars().all(|c| c.is_ascii_digit() || c == '-') { st.truncate(i); } }
            to = fsname::write_new(exp, &format!("{}_{}", st, now), e, &out).map_err(|e| fsname::why(&e, exp))?;
        } else { inst::write_atomic(&to, &out).map_err(|e| fsname::why(&e, &to))?; }
    }
    let mut notes = vec![format!("문서를 포트폴리오 폴더로 가져와 열었습니다: {} (원래 파일은 그대로)", nm(&to))];
    if miss > 0 { notes.push(format!("그림 {}장을 찾지 못했습니다. 문서와 같은 자리에 「그림」 폴더가 있는지 확인해 주세요", miss)); }
    Ok((nm(&to), notes))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("pas_open_{}_{}", n, std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d }
    #[test]
    fn brings_doc_and_its_pictures_without_overwriting() {
        let d = tmp("가져오기"); let (a, e) = (d.join("밖"), d.join("폴더"));
        for x in [a.join("그림"), e.join("그림")] { fs::create_dir_all(x).unwrap(); }
        fs::write(d.join("비밀.png"), "s").unwrap();
        fs::write(a.join("그림/1.png"), "new").unwrap(); fs::write(e.join("그림/1.png"), "old").unwrap(); fs::write(a.join("그림/2.png"), "two").unwrap();
        let doc = json!({"PAS문서": 1, "배치표": {"쪽": []}, "그림": {"추가그림/1.png": "그림/1.png", "추가그림/2.png": "그림/2.png", "추가그림/3.png": "../비밀.png", "추가그림/4.png": "그림/2.png.exe"}});
        let p = a.join("시험.pas.json"); fs::write(&p, doc.to_string()).unwrap();
        let (n, notes) = bring(&e, &p).unwrap();
        assert_eq!(n, "시험.pas.json");
        let v: Value = serde_json::from_slice(&fs::read(e.join(&n)).unwrap()).unwrap();
        assert_eq!(v["그림"]["추가그림/1.png"], "그림/1-2.png");
        assert_eq!((fs::read(e.join("그림/1.png")).unwrap(), fs::read(e.join("그림/1-2.png")).unwrap(), fs::read(e.join("그림/2.png")).unwrap()), (b"old".to_vec(), b"new".to_vec(), b"two".to_vec()));
        assert!(!e.join("비밀.png").exists() && notes[1].contains("그림 1장"), "{:?}", notes);
        assert_eq!(fs::read_to_string(&p).unwrap(), doc.to_string(), "원본은 그대로");
        // 다시 눌러도 늘지 않고, 폴더의 같은 이름이 다르면 새 이름
        assert_eq!(bring(&e, &p).unwrap().0, n);
        fs::write(e.join(&n), "{}").unwrap(); let m = bring(&e, &p).unwrap().0; assert!(m != n && m.ends_with(".pas.json")); assert_eq!(fs::read(e.join(&n)).unwrap(), b"{}");
        assert_eq!(bring(&e, &e.join(&m)).unwrap(), (m, vec![]), "이미 폴더 안이면 그대로");
        fs::write(a.join("x.json"), "{\"a\":1}").unwrap(); assert!(bring(&e, &a.join("x.json")).unwrap_err().contains("PAS 문서가 아니"));
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn only_our_key_and_listed_files() {
        assert!(allowed("POST", key(), "", "", 100));
        assert!(!allowed("GET", key(), "", "", 1) && !allowed("POST", "x", "", "", 1) && !allowed("POST", key(), "http://127.0.0.1:47611", "", 1) && !allowed("POST", key(), "", "cross-site", 1) && !allowed("POST", key(), "", "", 1 << 20));
        let d = tmp("목록"); let h = d.join("a.html"); fs::write(&h, "<p>").unwrap();
        for bad in ["a.html", "/없는/것.html", "/etc/passwd"] { assert!(push(Path::new(bad)).is_err(), "{}", bad); }
        push(&h).unwrap(); push(&h).unwrap();
        let Ok(Got::Json(l)) = api("GET", "", "", &d) else { panic!() };
        let mine: Vec<&Value> = l.as_array().unwrap().iter().filter(|x| x["이름"] == "a.html").collect(); assert_eq!(mine.len(), 1);
        let id = mine[0]["번호"].as_str().unwrap().to_string();
        assert!(matches!(api("GET", "/file", &id, &d), Ok(Got::Bytes(b)) if b == b"<p>"));
        assert!(api("GET", "/file", "/etc/passwd", &d).is_err());
        assert!(api("POST", "/drop", &id, &d).is_ok() && api("GET", "/file", &id, &d).is_err());
        let _ = fs::remove_dir_all(d);
    }
}
