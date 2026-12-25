//! v2.6.11 웹 뼈대 — 실행 파일 하나로 PC 안 뒤쪽 처리(이 PC 주소 127.0.0.1만)를 켜고 웹 화면을 연다.
//!
//! 하는 일:
//!   1) 포트폴리오 폴더(05 · 06 · 07 · 10 · 자료소스 가 있는 곳)를 찾는다
//!   2) 10_배치표 내보내기 의 가장 최근 문서로 시안 화면을 새로 만든다 (07\010_P-002_배치시안_화면)
//!   3) 127.0.0.1 에서 화면과 파일 다리(저장 · 열기 · 제안 받기)를 연다 — 브라우저가 폴더를 고를 필요가 없음
//!   4) Edge 앱 창(없으면 기본 브라우저)으로 화면을 띄운다
//! 이미 켜져 있으면 새로 켜지 않고 그 화면만 다시 띄운다.
//! 파일은 10 폴더 안에서만 읽고 쓴다(자료소스 원본은 읽기만 — 시안 만들 때).
use serde_json::{json, Value};
use crate::{inst, upd};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

pub const FIRST_PORT: u16 = 47611;
const SIGN: &str = "pas-web";

/// 포트폴리오 폴더 안의 길들
#[derive(Clone, Debug)]
pub struct Root { pub root: PathBuf, pub src: PathBuf, pub work: PathBuf, pub exp: PathBuf, pub out: PathBuf }

impl Root {
    pub fn at(root: &Path) -> Root {
        Root {
            root: root.to_path_buf(),
            src: root.join("자료소스"),
            work: root.join("06_단계별_작업소스(jpg_psd_png_etc)"),
            exp: root.join("10_배치표 내보내기"),
            out: root.join("07_단계별_작업결과(jpg_psd_png_etc)").join("010_P-002_배치시안_화면"),
        }
    }
    fn looks_ok(p: &Path) -> bool { p.join("10_배치표 내보내기").is_dir() && p.join("06_단계별_작업소스(jpg_psd_png_etc)").is_dir() }
    /// 주어진 폴더 → 실행 파일 자리에서 위로 → 지난번 기억 순으로 찾음
    pub fn find(given: Option<PathBuf>, remembered: Option<PathBuf>) -> Option<Root> {
        if let Some(g) = given { return if Self::looks_ok(&g) { Some(Root::at(&g)) } else { None }; }
        let mut starts: Vec<PathBuf> = vec![];
        if let Ok(e) = std::env::current_exe() { starts.push(e); }
        if let Ok(c) = std::env::current_dir() { starts.push(c); }
        for s in starts {
            for a in s.ancestors().take(8) { if Self::looks_ok(a) { return Some(Root::at(a)); } }
        }
        remembered.filter(|r| Self::looks_ok(r)).map(|r| Root::at(&r))
    }
}

// ───────────────────────── 작은 도움 ─────────────────────────
fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => { out.push(b' '); i += 1; }
            b'%' if i + 2 < b.len() => {
                let h = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|x| u8::from_str_radix(x, 16).ok());
                match h { Some(v) => { out.push(v); i += 3; } None => { out.push(b'%'); i += 1; } }
            }
            c => { out.push(c); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}
fn query(q: &str) -> Vec<(String, String)> {
    q.split('&').filter(|x| !x.is_empty()).map(|kv| { let (k, v) = kv.split_once('=').unwrap_or((kv, "")); (pct_decode(k), pct_decode(v)) }).collect()
}
fn qget<'a>(q: &'a [(String, String)], k: &str) -> &'a str { q.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str()).unwrap_or("") }

/// 10 폴더 안의 상대 길만 받음 (.. · 드라이브 · 절대 길 거부)
pub fn safe_join(base: &Path, rel: &str) -> Option<PathBuf> {
    let rel = rel.replace('\\', "/");
    let mut p = base.to_path_buf();
    for c in Path::new(&rel).components() {
        match c { Component::Normal(x) => { let s = x.to_string_lossy(); if s.contains(':') { return None; } p.push(x) } Component::CurDir => {}, _ => return None }
    }
    Some(p)
}
fn mime(p: &Path) -> &'static str {
    match p.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
        Some("json") => "application/json; charset=utf-8", Some("html") => "text/html; charset=utf-8", Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg", Some("webp") => "image/webp", Some("gif") => "image/gif", Some("svg") => "image/svg+xml",
        Some("txt") | Some("md") => "text/plain; charset=utf-8", _ => "application/octet-stream",
    }
}
pub fn token() -> String {
    let mut b = [0u8; 32];
    inst::random(&mut b);
    b.iter().map(|x| char::from(b"abcdefghijkmnpqrstuvwxyz23456789"[(*x % 32) as usize])).collect()
}

// ───────────────────────── HTTP ─────────────────────────
struct Req { method: String, path: String, q: Vec<(String, String)>, headers: Vec<(String, String)>, body: Vec<u8> }
impl Req { fn h(&self, k: &str) -> &str { self.headers.iter().find(|(a, _)| a.eq_ignore_ascii_case(k)).map(|(_, v)| v.as_str()).unwrap_or("") } }

/// 요청의 머리만 읽음 (머리는 64KB까지). 몸은 열쇠를 확인한 뒤 read_body 로
fn read_req(s: &mut TcpStream) -> Option<(Req, usize, BufReader<TcpStream>)> {
    let mut r = BufReader::new(s.try_clone().ok()?);
    let mut head = (&mut r).take(64 * 1024);
    let mut line = String::new();
    head.read_line(&mut line).ok()?;
    let mut it = line.split_whitespace();
    let method = it.next()?.to_string();
    let target = it.next()?.to_string();
    let mut headers = vec![];
    loop {
        let mut l = String::new();
        if head.read_line(&mut l).ok()? == 0 || !l.ends_with('\n') { return None; } // 잘렸거나 64KB를 넘음
        let l = l.trim_end();
        if l.is_empty() { break; }
        if let Some((k, v)) = l.split_once(':') { headers.push((k.trim().to_string(), v.trim().to_string())); }
    }
    let len: usize = headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("content-length")).and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
    if len > 512 * 1024 * 1024 { return None; }
    let (p, q) = target.split_once('?').unwrap_or((&target, ""));
    Some((Req { method, path: pct_decode(p), q: query(q), headers, body: vec![] }, len, r))
}
/// 몸: 온 만큼만 늘려 가며 읽음 (적힌 길이를 미리 잡지 않음)
fn read_body(r: &mut BufReader<TcpStream>, len: usize) -> Option<Vec<u8>> {
    let mut body = vec![];
    r.take(len as u64).read_to_end(&mut body).ok()?;
    if body.len() == len { Some(body) } else { None }
}
fn send(s: &mut TcpStream, code: u16, ctype: &str, body: &[u8]) {
    let reason = match code { 200 => "OK", 400 => "Bad Request", 403 => "Forbidden", 404 => "Not Found", 409 => "Conflict", 405 => "Method Not Allowed", _ => "Error" };
    let head = format!("HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n{}Connection: close\r\n\r\n", code, reason, ctype, body.len(), if ctype.starts_with("text/html") { csp(body) } else { String::new() });
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body);
    let _ = s.flush();
}
/// 화면에 붙이는 보안 머리: 만들 때 표를 붙인 스크립트만 돌게 (문서 속 글이 프로그램으로 돌지 않게).
/// 그림은 이 PC 것만 (바깥 그림 주소로 문서 내용이 새지 않게), 다른 웹 페이지는 이 화면을 자기 안에 끼울 수 없음 (「허락」을 속여 누르게 하지 못하게)
fn csp(html: &[u8]) -> String {
    let head = String::from_utf8_lossy(&html[..html.len().min(4096)]).into_owned();
    let Some(n) = head.split_once("name=\"pas-nonce\" content=\"").and_then(|x| x.1.split('"').next()).filter(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_alphanumeric())) else { return String::new() };
    format!("Content-Security-Policy: script-src 'nonce-{}' 'wasm-unsafe-eval'; object-src 'none'; base-uri 'none'; connect-src 'self' data: blob:; img-src 'self' data: blob:; media-src 'self' data: blob:; frame-src 'self' data: blob:; form-action 'none'; frame-ancestors 'self'\r\n", n)
}
fn send_json(s: &mut TcpStream, code: u16, v: &Value) { send(s, code, "application/json; charset=utf-8", v.to_string().as_bytes()); }

pub struct Server { pub port: u16, pub token: String, pub exp: PathBuf, pub html: std::sync::Mutex<Vec<u8>>, pub ver: String, pub root: PathBuf,
    /// v2.6.14 문서 바꿔 열기 · 페이지 차례: 화면을 새로 만들 때 쓰는 폴더들 · 화면에 넣을 다리 이름
    pub dirs: Root, pub dir: String,
    /// v2.6.13 업데이터: 90 폴더에 들어온 새 실행 파일 (보이는 이름, 길)
    pub upd: std::sync::Mutex<Option<(String, PathBuf)>>,
    /// v2.6.20 바꾸는 중 · 실패 까닭 · 이 폴더의 지문
    pub swap: upd::State, pub fp: String,
    /// v2.6.14 화면이 떠 있는지: 화면마다 이어 둔 줄 수 · 마지막으로 줄이 끊긴 때 · 지금 하는 일(저장 등) 수
    pub here: Here }

/// v2.6.14 「PAS 화면을 닫으면 검은 창도 꺼짐」 (작가 12-24).
/// 화면은 /api/here 줄 하나를 붙들고 있음 — 창을 닫으면 줄이 끊기므로 창을 줄여 두거나 오래 가만히 두어도 꺼지지 않음.
#[derive(Default)]
pub struct Here { pub live: std::sync::atomic::AtomicUsize, pub seen: std::sync::atomic::AtomicBool, pub busy: std::sync::atomic::AtomicUsize, pub gone: std::sync::Mutex<Option<std::time::Instant>> }
/// 새로고침 · 새 버전으로 바꾸기 때 화면이 잠깐 사라지는 동안 기다리는 시간
const GRACE: Duration = Duration::from_secs(8);
impl Here {
    fn enter(&self) { use std::sync::atomic::Ordering::SeqCst; self.live.fetch_add(1, SeqCst); self.seen.store(true, SeqCst); if let Ok(mut g) = self.gone.lock() { *g = None; } }
    fn leave(&self) { use std::sync::atomic::Ordering::SeqCst; if self.live.fetch_sub(1, SeqCst) == 1 { if let Ok(mut g) = self.gone.lock() { *g = Some(std::time::Instant::now()); } } }
    /// 이제 꺼도 되는가: 화면이 한 번이라도 떴고, 지금 하나도 없고, 저장 중인 것이 없고, 기다리는 시간이 지남
    pub fn over(&self, grace: Duration) -> bool {
        use std::sync::atomic::Ordering::SeqCst;
        self.seen.load(SeqCst) && self.live.load(SeqCst) == 0 && self.busy.load(SeqCst) == 0 && self.gone.lock().ok().and_then(|g| g.map(|t| t.elapsed() >= grace)).unwrap_or(false)
    }
}
struct Busy<'a>(&'a Here);
impl<'a> Busy<'a> { fn new(h: &'a Here) -> Self { h.busy.fetch_add(1, std::sync::atomic::Ordering::SeqCst); Busy(h) } }
impl Drop for Busy<'_> { fn drop(&mut self) { self.0.busy.fetch_sub(1, std::sync::atomic::Ordering::SeqCst); } }
#[cfg(test)]
mod here_tests {
    use super::*;
    #[test]
    fn closes_only_after_screen_gone() {
        let h = Here::default();
        assert!(!h.over(Duration::ZERO), "화면이 한 번도 안 떴으면 끄지 않음");
        h.enter(); h.enter(); h.leave();
        assert!(!h.over(Duration::ZERO), "다른 창이 남아 있으면 끄지 않음");
        h.leave();
        assert!(!h.over(Duration::from_secs(60)), "기다리는 시간 안에는 끄지 않음");
        { let _b = Busy::new(&h); assert!(!h.over(Duration::ZERO), "저장 중에는 끄지 않음"); }
        assert!(h.over(Duration::ZERO));
        h.enter(); assert!(!h.over(Duration::ZERO), "새로고침으로 돌아오면 끄지 않음");
    }
}

impl Server {
    fn dir_name(&self) -> String { self.exp.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default() }
    fn handle(&self, mut s: TcpStream) {
        let _ = s.set_read_timeout(Some(Duration::from_secs(60)));
        let Some((mut r, len, mut reader)) = read_req(&mut s) else { return };
        // 이 PC 주소로 부른 것만 (다른 이름으로 우회해 들어오는 것 막기)
        let host = r.h("host");
        let ok_host = [format!("127.0.0.1:{}", self.port), format!("localhost:{}", self.port)];
        if !ok_host.iter().any(|h| h == host) { return send(&mut s, 403, "text/plain; charset=utf-8", "host".as_bytes()); }
        if r.path == "/api/ping" {
            let up = self.upd.lock().ok().and_then(|u| u.as_ref().map(|x| x.0.clone()));
            return send_json(&mut s, 200, &json!({"ok": true, "sign": SIGN, "ver": self.ver, "dir": self.dir_name(), "update": up, "boot": std::process::id(), "root": self.fp, "updateError": self.swap.error.lock().ok().and_then(|e| e.clone())}));
        }
        if r.method == "GET" && (r.path == "/" || r.path == "/index.html") { let h = self.html.lock().map(|h| h.clone()).unwrap_or_default(); return send(&mut s, 200, "text/html; charset=utf-8", &h); }
        if r.path == "/favicon.ico" { return send(&mut s, 404, "text/plain", b""); }
        if !r.path.starts_with("/api/") { return send(&mut s, 404, "text/plain; charset=utf-8", "없음".as_bytes()); }
        // 파일 다리는 화면이 받은 표만 (다른 웹 페이지가 몰래 부르지 못하게)
        if !inst::same(r.h("x-pas-token"), &self.token) { return send(&mut s, 403, "text/plain; charset=utf-8", "token".as_bytes()); }
        if r.path == "/api/here" { return self.stay(s); }
        let _busy = Busy::new(&self.here);
        match read_body(&mut reader, len) { Some(b) => r.body = b, None => return }
        let res = self.api(&r);
        match res {
            Ok(Reply::Json(v)) => send_json(&mut s, 200, &v),
            Ok(Reply::Bytes(ct, b)) => send(&mut s, 200, ct, &b),
            Err((code, m)) => send(&mut s, code, "text/plain; charset=utf-8", m.as_bytes()),
        }
    }
    /// 화면이 떠 있는 동안 이어 두는 줄: 2초마다 점 하나 — 창이 닫히면 보내기가 실패해 끝남
    fn stay(&self, mut s: TcpStream) {
        if s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nTransfer-Encoding: chunked\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n1\r\n.\r\n").is_err() { return; }
        let _ = s.set_write_timeout(Some(Duration::from_secs(20)));
        let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
        self.here.enter();
        crate::openmark::touch(&self.exp);
        let mut said = std::time::Instant::now();
        let mut b = [0u8; 16];
        loop {
            if said.elapsed() > Duration::from_secs(10) { crate::openmark::touch(&self.exp); said = std::time::Instant::now(); }
            // 읽기가 0이면 화면이 줄을 놓은 것 (바로 앎), 시간이 다 되면 점 하나 보내 봄
            match s.read(&mut b) {
                Ok(0) => break,
                Ok(_) => {}
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => { if s.write_all(b"1\r\n.\r\n").is_err() { break; } }
                Err(_) => break,
            }
        }
        self.here.leave();
        if self.here.live.load(std::sync::atomic::Ordering::SeqCst) == 0 { crate::openmark::clear(&self.exp); }
    }
    /// 문서를 굳히고 페이지 차례를 고쳐 새 이름으로 저장 → (새 문서, 한 일)
    fn arrange(&self, p: &Path, list: &[Value]) -> Result<(PathBuf, String), String> {
        let v = crate::sian_build::read_json(p)?;
        let pas = v.get("PAS문서").is_some();
        let (mut plan, mut set, pics, log, ver) = if pas {
            let k = (v["통합정보"].clone(), v["그림"].clone(), v["기록"].clone(), v["판번호"].as_i64().unwrap_or(0));
            let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_default();
            (crate::sian_build::bake_pas(v, &self.dirs.src, &dir)?.0, k.0, k.1, k.2, k.3)
        } else { (v, Value::Null, json!({}), json!([]), 0) };
        let before = plan.clone();
        let msg = pas_core::pages::arrange(&mut plan, list)?;
        pas_core::pages::recount(&mut set, &before, &plan);
        // 굳히면서 그림 길이 「그림/x」로 바뀌었으므로 그림 지도도 그 이름으로
        let mut gm = serde_json::Map::new();
        if let Some(o) = pics.as_object() { for t in o.values().filter_map(|t| t.as_str()) { gm.insert(t.into(), json!(t)); } }
        let stem = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let mut stem = stem.trim_end_matches(".json").trim_end_matches(".pas").to_string();
        if let Some(i) = stem.rfind('_') { let t = &stem[i + 1..]; if t.len() >= 13 && t.chars().all(|c| c.is_ascii_digit() || c == '-') { stem.truncate(i); } }
        let out = loop {
            let now = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
            let f = self.exp.join(format!("{}_{}.pas.json", stem, now));
            if !f.exists() { break f; }
            std::thread::sleep(Duration::from_millis(300));
        };
        let now = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
        let doc = json!({"PAS문서": 1, "판번호": ver + 1, "만든때": now, "고친때": now, "배치표": plan, "통합정보": set, "그림": gm, "기록": log});
        let tmp = out.with_extension("쓰는중");
        fs::write(&tmp, doc.to_string()).and_then(|_| fs::rename(&tmp, &out)).map_err(|e| e.to_string())?;
        Ok((out, msg))
    }
    /// 명령어 표 자리: 실행 파일과 같은 폴더 (_Update에서 켰으면 그 위 폴더). 쓸 수 없으면 포트폴리오 폴더
    fn cmds_path(&self) -> PathBuf {
        let dir = std::env::var_os("PAS_CMDS_DIR").map(PathBuf::from).or_else(|| std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf())).map(|d| if d.file_name().map(|n| n == "_Update").unwrap_or(false) { d.parent().map(|x| x.to_path_buf()).unwrap_or(d) } else { d }));
        for d in dir.into_iter().chain([self.root.clone()]) {
            let p = d.join(CMDS);
            if p.is_file() || fs::write(&p, format!("\u{feff}{}", include_str!("../v9/PAS_명령어표.txt"))).is_ok() { return p; }
        }
        self.root.join(CMDS)
    }
    fn api(&self, r: &Req) -> Result<Reply, (u16, String)> {
        let bad = |m: &str| (400u16, m.to_string());
        match (r.method.as_str(), r.path.as_str()) {
            ("GET", "/api/list") => {
                let d = safe_join(&self.exp, qget(&r.q, "sub")).ok_or_else(|| bad("길"))?;
                let ext = qget(&r.q, "ext").to_lowercase();
                let mut out = vec![];
                if let Ok(rd) = fs::read_dir(&d) {
                    for e in rd.flatten() {
                        let Ok(m) = e.metadata() else { continue };
                        if !m.is_file() { continue; }
                        let n = e.file_name().to_string_lossy().to_string();
                        if !ext.is_empty() && !n.to_lowercase().ends_with(&ext) { continue; }
                        let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
                        out.push(json!({"name": n, "t": t, "size": m.len()}));
                    }
                }
                Ok(Reply::Json(Value::Array(out)))
            }
            ("GET", "/api/read") => {
                let p = safe_join(&self.exp, qget(&r.q, "path")).ok_or_else(|| bad("길"))?;
                let b = fs::read(&p).map_err(|_| (404u16, "없음".to_string()))?;
                Ok(Reply::Bytes(mime(&p), b))
            }
            ("POST", "/api/write") => {
                let rel = qget(&r.q, "path");
                if rel.is_empty() { return Err(bad("길")); }
                let p = safe_join(&self.exp, rel).ok_or_else(|| bad("길"))?;
                if let Some(d) = p.parent() { fs::create_dir_all(d).map_err(|e| (500u16, e.to_string()))?; }
                inst::write_atomic(&p, &r.body).map_err(|e| (500u16, e.to_string()))?;
                Ok(Reply::Json(json!({"ok": true})))
            }
            ("POST", "/api/move") => {
                let from = safe_join(&self.exp, qget(&r.q, "path")).ok_or_else(|| bad("길"))?;
                let to_dir = safe_join(&self.exp, qget(&r.q, "to")).ok_or_else(|| bad("길"))?;
                let name = from.file_name().ok_or_else(|| bad("길"))?.to_owned();
                fs::create_dir_all(&to_dir).map_err(|e| (500u16, e.to_string()))?;
                let dst = to_dir.join(name);
                if fs::rename(&from, &dst).is_err() {
                    fs::copy(&from, &dst).map_err(|e| (500u16, e.to_string()))?;
                    fs::remove_file(&from).map_err(|e| (500u16, e.to_string()))?;
                }
                Ok(Reply::Json(json!({"ok": true})))
            }
            // v2.6.14 10 폴더의 문서를 바탕으로 화면을 새로 만듦. 몸에 페이지 차례 목록이 있으면 그대로 고친 새 문서를 저장해 그것으로 (옛 문서는 그대로 남음)
            ("POST", "/api/open") => {
                let rel = qget(&r.q, "path");
                let p = safe_join(&self.exp, rel).filter(|p| p.is_file()).ok_or((404u16, "그 문서가 없습니다".to_string()))?;
                let list: Value = if r.body.is_empty() { Value::Null } else { serde_json::from_slice(&r.body).map_err(|_| bad("목록"))? };
                let e5 = |e: String| (500u16, e);
                let (path, msg) = match list.as_array() { Some(l) => self.arrange(&p, l).map_err(e5)?, None => (p, String::new()) };
                let o = build_safe(&self.dirs, &path).map_err(e5)?;
                let html = fs::read_to_string(&o.html).map_err(|e| (500u16, e.to_string()))?;
                *self.html.lock().map_err(|_| (500u16, "화면".to_string()))? = inject(&html, &self.token, &self.dir, &Value::Null).into_bytes();
                let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                println!("[{}] 문서를 바꿔 엽니다: {} {}", self.ver, name, msg);
                Ok(Reply::Json(json!({"ok": true, "name": name, "msg": msg})))
            }
            // v2.6.17 명령어 표: 실행 파일 옆 PAS_명령어표.txt (없으면 기본 표로 만들어 둠). POST = 메모장으로 열기
            ("GET", "/api/cmds") => { let p = self.cmds_path(); Ok(Reply::Bytes("text/plain; charset=utf-8", read_text(&fs::read(&p).unwrap_or_default()).into_bytes())) }
            ("POST", "/api/cmds") => {
                let p = self.cmds_path();
                if !p.is_file() { return Err((500, "명령어 표를 만들 수 없습니다".into())); }
                open_text(&p).map_err(|e| (500u16, e.to_string()))?;
                Ok(Reply::Json(json!({"ok": true})))
            }
            // v2.6.20 인쇄용 PDF: 화면이 넘긴 문서를 바로 PDF 파일로 (GET = 어디까지 했는지)
            ("POST", "/api/pdf") => {
                let mm = |k: &str, d: f64| qget(&r.q, k).parse::<f64>().ok().filter(|v| (10.0..=5000.0).contains(v)).unwrap_or(d);
                crate::pdfjob::make(&self.exp, &self.dir, qget(&r.q, "name"), (mm("w", 297.0), mm("h", 210.0)), &r.body).map(Reply::Json)
            }
            ("GET", "/api/pdf") => Ok(Reply::Json(json!({"말": crate::pdfjob::now()}))),
            ("POST", "/api/pdf-stop") => { crate::pdfjob::stop(); Ok(Reply::Json(json!({"ok": true}))) }
            ("POST", "/api/pdf-open") => {
                let p = safe_join(&self.exp, qget(&r.q, "path")).filter(|p| p.is_file() && p.extension().map(|e| e == "pdf").unwrap_or(false)).ok_or((404u16, "그 PDF가 없습니다".to_string()))?;
                crate::pdfjob::open(&p, qget(&r.q, "what") == "dir").map_err(|e| (500u16, e.to_string()))?;
                Ok(Reply::Json(json!({"ok": true})))
            }
            // v2.6.21 화면 설정 (패널 모양 · 밝기 …) — 이 PC에만
            ("POST", "/api/ui") => { crate::uiset::store(&ui_file(), &r.body).map_err(|e| (400u16, e))?; Ok(Reply::Json(json!({"ok": true}))) }
            ("POST", "/api/update") => {
                use std::sync::atomic::Ordering::SeqCst;
                let c = self.upd.lock().ok().and_then(|u| u.clone()).ok_or((404u16, "새 버전이 없습니다".to_string()))?;
                if self.swap.busy.swap(true, SeqCst) { return Err((409, "이미 새 버전으로 바꾸는 중입니다".into())); }
                if let Ok(mut e) = self.swap.error.lock() { *e = None; }
                let sw = upd::apply(&c.1, self.port, &self.root).map_err(|e| { self.swap.busy.store(false, SeqCst); (500u16, e) })?;
                println!("[{}] 새 버전을 켭니다: {} (켜진 것을 확인하면 이 창은 닫힙니다)", self.ver, c.0);
                if let Ok(mut p) = self.swap.pending.lock() { *p = Some(sw); }
                // 대답을 보낸 뒤 듣는 곳을 깨움 → 자리를 비우고 새 본체를 기다림
                let port = self.port;
                std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(500)); let _ = TcpStream::connect(("127.0.0.1", port)); });
                Ok(Reply::Json(json!({"ok": true, "to": c.0})))
            }
            _ => Err((405, "모르는 일".into())),
        }
    }
}
const CMDS: &str = "PAS_명령어표.txt";
/// 메모장이 어떤 방식으로 저장했든 읽음 (UTF-8 · UTF-16 · 옛 한글 ANSI)
fn read_text(b: &[u8]) -> String {
    if b.starts_with(&[0xFF, 0xFE]) { return encoding_rs::UTF_16LE.decode(b).0.into_owned(); }
    if b.starts_with(&[0xFE, 0xFF]) { return encoding_rs::UTF_16BE.decode(b).0.into_owned(); }
    match std::str::from_utf8(b) { Ok(s) => s.trim_start_matches('\u{feff}').to_string(), Err(_) => encoding_rs::EUC_KR.decode(b).0.into_owned() }
}
fn open_text(p: &Path) -> std::io::Result<()> {
    let app = if cfg!(windows) { "notepad.exe" } else { "true" };
    std::process::Command::new(app).arg(p).spawn().map(|_| ())
}
enum Reply { Json(Value), Bytes(&'static str, Vec<u8>) }

fn ms_of(p: &Path) -> Option<u64> { fs::metadata(p).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_millis() as u64) }
/// 가장 최근에 저장한 PAS 문서의 때 (자동 저장이 이보다 새것이면 저장하지 않은 작업이 있음)
fn newest_t(exp: &Path) -> u64 {
    fs::read_dir(exp).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().map(|n| n.to_string_lossy().ends_with(".pas.json")).unwrap_or(false)).filter_map(|p| ms_of(&p)).max().unwrap_or(0)
}
/// 업데이트 바로 앞의 자동 저장(10분 안)이 바탕으로 삼은 문서
pub fn resume_plan(exp: &Path, work: &Path) -> Option<PathBuf> {
    let (t, p) = fs::read_dir(exp.join("자동저장")).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "json").unwrap_or(false)).filter_map(|p| ms_of(&p).map(|t| (t, p))).max()?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
    if now.saturating_sub(t) > 600_000 { return None; }
    let v: Value = serde_json::from_str(fs::read_to_string(p).ok()?.trim_start_matches('\u{feff}')).ok()?;
    let name = v["바탕"]["이름"].as_str().filter(|n| !n.is_empty() && !n.contains(['/', '\\']))?;
    [exp, work].iter().map(|d| d.join(name)).find(|p| p.is_file())
}
fn nonce_of(html: &str) -> String {
    html.find("<head>").and_then(|i| html[i + 6..].trim_start().strip_prefix("<meta name=\"pas-nonce\" content=\"")).and_then(|x| x.split('"').next()).filter(|n| n.bytes().all(|c| c.is_ascii_alphanumeric())).unwrap_or("").to_string()
}
/// 화면 HTML 머리에 다리 표를 넣음 (화면이 이걸 보고 폴더 고르기 대신 뒤쪽 처리를 씀)
pub fn inject(html: &str, token: &str, dir: &str, resume: &Value) -> String {
    // 화면을 만들 때 머리에 적어 둔 표 (없는 화면이면 빈 값 → 보안 머리를 붙이지 않음)
    let n = nonce_of(html);
    let tag = format!("<script nonce=\"{n}\">window.__pasToken={};window.__pasDir={};window.__pasResume={};</script><script nonce=\"{n}\">{}</script><script nonce=\"{n}\">{}</script>", Value::from(token), Value::from(dir), resume, crate::uiset::page_js(&ui_file()), upd::PAGE_JS);
    // 표를 적은 줄은 머리 맨 앞에 (보안 머리를 붙일 때 읽음)
    let meta = if n.is_empty() { String::new() } else { format!("<meta name=\"pas-nonce\" content=\"{}\">", n) };
    match html.find("<head>") { Some(i) => format!("{}{}{}{}", &html[..i + 6], meta, tag, &html[i + 6..]), None => format!("{}{}", tag, html) }
}

/// 이미 켜진 PAS 화면이 있는가 → 그 포트 (판이 같을 때만)
pub fn running(port: u16) -> Option<u16> { running_ver(port).map(|(p, _)| p) }

/// 이미 켜진 PAS 화면 → (포트, 그 판)
pub fn running_ver(port: u16) -> Option<(u16, String)> {
    for p in port..port + 10 {
        let Ok(mut s) = TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], p)), Duration::from_millis(300)) else { continue };
        let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = s.write_all(format!("GET /api/ping HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n", p).as_bytes());
        let mut b = String::new();
        let _ = s.read_to_string(&mut b);
        if b.contains(SIGN) {
            let v = b.find('{').and_then(|i| serde_json::from_str::<Value>(&b[i..]).ok()).and_then(|j| j["ver"].as_str().map(String::from)).unwrap_or_default();
            return Some((p, v));
        }
    }
    None
}

/// 켜져 있는 PAS 들 (자리, 버전, 폴더 지문) — 자리마다 한꺼번에 물음
fn running_all(port: u16) -> Vec<(u16, String, String)> {
    let hs: Vec<_> = (port..port + 40).map(|p| std::thread::spawn(move || ping(p).map(|j| (p, j["ver"].as_str().unwrap_or("").to_string(), j["root"].as_str().unwrap_or("").to_string())))).collect();
    hs.into_iter().filter_map(|h| h.join().ok().flatten()).collect()
}
fn ping(p: u16) -> Option<Value> {
    let mut s = TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], p)), Duration::from_millis(300)).ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    s.write_all(format!("GET /api/ping HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n", p).as_bytes()).ok()?;
    let mut b = String::new();
    let _ = s.take(64 * 1024).read_to_string(&mut b);
    if !b.contains(SIGN) { return None; }
    b.find('{').and_then(|i| serde_json::from_str::<Value>(&b[i..]).ok())
}

pub fn bind(port: u16) -> Option<(TcpListener, u16)> {
    for p in port..port + 20 { if let Ok(l) = TcpListener::bind(("127.0.0.1", p)) { return Some((l, p)); } }
    None
}

pub fn serve(l: TcpListener, srv: Server) {
    let srv = Arc::new(srv);
    for c in l.incoming() {
        let Ok(c) = c else { continue };
        let s2 = srv.clone();
        std::thread::spawn(move || s2.handle(c));
    }
}

/// 화면 띄우기: 작가님 PC의 「기본 브라우저」로 — Chrome · Edge · Brave · Whale 처럼 앱 창을 지원하면 앱 창, 아니면 그냥 새 창.
/// v2.6.13 작가님 「출력을 누르면 edge가 열리는 문제(기본브라우저설정)」 — 예전엔 Edge 앱 창을 먼저 썼음.
pub fn open_browser(url: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        if let Some(exe) = default_browser_exe() {
            let name = exe.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            let app = ["chrome.exe", "msedge.exe", "brave.exe", "whale.exe", "vivaldi.exe", "opera.exe"].iter().any(|n| name == *n);
            let arg = if app { format!("--app={}", url) } else { url.to_string() };
            if std::process::Command::new(&exe).arg(arg).spawn().is_ok() { return; }
        }
        let _ = std::process::Command::new("cmd").args(["/c", "start", "", url]).creation_flags(NO_WINDOW).spawn();
    }
    #[cfg(not(windows))]
    {
        if std::env::var_os("PAS_NO_BROWSER").is_none() { let _ = std::process::Command::new("xdg-open").arg(url).spawn(); }
    }
}

/// 윈도 기본 브라우저 실행 파일: HKCU …\UrlAssociations\https\UserChoice 의 ProgId → HKCR\<ProgId>\shell\open\command
#[cfg(windows)]
fn default_browser_exe() -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let reg = |key: &str, val: Option<&str>| -> Option<String> {
        let mut c = std::process::Command::new("reg");
        c.arg("query").arg(key);
        match val { Some(v) => { c.arg("/v").arg(v); } None => { c.arg("/ve"); } }
        let o = c.creation_flags(NO_WINDOW).output().ok()?;
        let t = String::from_utf8_lossy(&o.stdout).to_string();
        t.lines().find_map(|l| l.split_once("REG_SZ").or_else(|| l.split_once("REG_EXPAND_SZ")).map(|(_, v)| v.trim().to_string())).filter(|v| !v.is_empty())
    };
    let prog = ["https", "http"].iter().find_map(|p| reg(&format!(r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{}\UserChoice", p), Some("ProgId")))?;
    let cmd = reg(&format!(r"HKCR\{}\shell\open\command", prog), None)?;
    exe_of_cmd(&cmd)
}
/// 명령 줄 맨 앞의 실행 파일 길: "C:\…\chrome.exe" --single-argument %1 → C:\…\chrome.exe
#[cfg_attr(not(windows), allow(dead_code))]
fn exe_of_cmd(cmd: &str) -> Option<PathBuf> {
    let c = cmd.trim();
    let p = if let Some(r) = c.strip_prefix('"') { r.split('"').next()?.to_string() } else {
        let lo = c.to_lowercase(); let i = lo.find(".exe")? + 4; c[..i].to_string()
    };
    let p = PathBuf::from(p);
    if p.exists() || cfg!(test) { Some(p) } else { None }
}
#[cfg(test)]
mod browser_tests {
    #[test]
    fn exe_of_cmd_parses() {
        assert_eq!(super::exe_of_cmd(r#""C:\Program Files\Google\Chrome\Application\chrome.exe" --single-argument %1"#).unwrap().to_string_lossy(), r"C:\Program Files\Google\Chrome\Application\chrome.exe");
        assert_eq!(super::exe_of_cmd(r"C:\x\firefox.exe -osint -url %1").unwrap().to_string_lossy(), r"C:\x\firefox.exe");
    }
}

fn pas_home() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(|| PathBuf::from(".")).join("PAS")
}
/// v2.6.13 기억 파일: 05\_System\설정.json 이 있으면 거기(폴더째 다른 PC로 옮겨도 따라감), 없으면 이 PC의 AppData\PAS\경로.json
fn mem_file() -> PathBuf { crate::sysdir::of_exe().map(|s| s.join("설정.json")).unwrap_or_else(|| pas_home().join("경로.json")) }
fn ui_file() -> PathBuf { mem_file().with_file_name(crate::uiset::FILE) }
pub fn remembered_root() -> Option<PathBuf> {
    let t = fs::read_to_string(mem_file()).or_else(|_| fs::read_to_string(pas_home().join("경로.json"))).ok()?;
    let v: Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()?;
    v["포트폴리오"].as_str().map(PathBuf::from)
}
fn remember_root(p: &Path) {
    let f = mem_file();
    // 읽지 못하는 설정은 덮지 않음 (손으로 고치다 틀린 것까지 모두 지워지지 않게)
    let mut v: Value = match fs::read(&f) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({}),
        Err(_) => return,
        Ok(b) => match serde_json::from_slice::<Value>(b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&b)) {
            Ok(v) if v.is_object() => v,
            _ => { println!("  설정 파일을 읽지 못해 그대로 둡니다: {}", f.display()); return; }
        },
    };
    let s = p.to_string_lossy().to_string();
    if v["포트폴리오"].as_str() == Some(s.as_str()) { return; }
    v["포트폴리오"] = json!(s);
    if let Some(d) = f.parent() { let _ = fs::create_dir_all(d); }
    let _ = inst::write_atomic(&f, serde_json::to_string_pretty(&v).unwrap_or_default().as_bytes());
}

/// 시안 만들기. 문서가 이상해 만들다 멈춰도 프로그램은 살아 있고 까닭을 돌려줌
fn build_safe(d: &Root, plan: &Path) -> Result<crate::sian_build::Out, String> {
    std::panic::catch_unwind(|| crate::sian_build::build(&d.src, &d.work, &d.out, &plan.to_string_lossy(), "", None))
        .unwrap_or_else(|_| Err("문서 속 값이 예상과 달라 읽지 못했습니다".into()))
}
/// 켤 때의 화면: 고른 문서 → 최근 문서 차례로 → 지난번 화면 → 까닭만 적은 화면. 돌려줌 = (화면, 알릴 말, 지난번 화면인가)
fn first_page(r: &Root, want: Option<PathBuf>, ver: &str) -> Result<(String, String, bool), String> {
    let mut plans: Vec<PathBuf> = want.into_iter().collect();
    for p in crate::sian_build::plans(&r.work, &r.exp) { if !plans.contains(&p) { plans.push(p); } }
    if plans.is_empty() { return Err("10_배치표 내보내기 에 문서가 없습니다".into()); }
    let name = |p: &Path| p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let mut bad: Vec<String> = vec![];
    for plan in plans.iter().take(6) {
        println!("[{}] 문서로 화면을 만듭니다: {} (잠시 걸립니다)", ver, name(plan));
        match build_safe(r, plan).and_then(|o| fs::read_to_string(&o.html).map_err(|e| e.to_string())) {
            Ok(html) => {
                let note = if bad.is_empty() { String::new() } else { format!("열지 못한 문서가 있어 「{}」을 열었습니다.\n{}", name(plan), bad.join("\n")) };
                return Ok((html, note, false));
            }
            Err(e) => { println!("[{}] 열지 못했습니다: {} — {}", ver, name(plan), e); bad.push(format!("· {} — {}", name(plan), e)); }
        }
    }
    let last = fs::read_dir(&r.out).ok().into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == "html").unwrap_or(false))
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
    if let Some(html) = last.and_then(|p| fs::read_to_string(p).ok()) { return Ok((html, format!("문서를 열지 못해 지난번 화면을 띄웠습니다. 저장하기 전에 아래 문서를 확인해 주세요.\n{}", bad.join("\n")), true)); }
    Ok(("<!doctype html><html lang=\"ko\"><head><meta charset=\"utf-8\"><title>PAS 포트폴리오</title></head><body></body></html>".into(), format!("문서를 열지 못했습니다.\n{}", bad.join("\n")), false))
}
/// 화면 위에 알릴 말 (글은 글자로만 넣음)
fn with_notice(html: String, note: &str) -> String {
    if note.is_empty() { return html; }
    let js = format!("<script nonce=\"{}\">addEventListener('DOMContentLoaded',function(){{var b=document.createElement('div');b.id='openNote';b.style.cssText='position:fixed;left:50%;top:110px;transform:translateX(-50%);z-index:99998;background:#fff;color:#1B272B;border:2px solid #C23B33;border-radius:10px;padding:12px 16px;font:13px/1.5 sans-serif;white-space:pre-wrap;max-width:640px;box-shadow:0 6px 24px rgba(0,0,0,.25)';b.textContent={};var c=document.createElement('button');c.textContent='닫기';c.style.cssText='display:block;margin-top:8px';c.addEventListener('click',function(){{b.remove()}});b.appendChild(c);document.body.appendChild(b)}})</script>", nonce_of(&html), Value::from(note).to_string().replace('<', "\\u003c"));
    // 화면 글 안에도 </body> 가 있을 수 있어 맨 뒤 것
    match html.rfind("</body>") { Some(i) => format!("{}{}{}", &html[..i], js, &html[i..]), None => html + &js }
}

/// 실행 파일 하나로: 폴더 찾기 → 시안 만들기 → 뒤쪽 처리 켜기 → 화면 띄우기 (창을 닫을 때까지 돎)
pub fn run(given: Option<PathBuf>, sian: Option<PathBuf>, ver: &str) -> Result<(), String> { run_at(given, sian, ver, None) }
/// take = 업데이터가 넘겨준 자리(옛 버전이 쓰던 포트) — 그 자리가 비기를 기다려 같은 자리에 켜고 화면은 새로 띄우지 않음(화면이 스스로 다시 불러옴)
pub fn run_at(given: Option<PathBuf>, sian: Option<PathBuf>, ver: &str, take: Option<u16>) -> Result<(), String> {
    let full = format!("{} #{}", ver, crate::sian_build::build_mark());
    let ver = full.as_str();
    if take.is_some() { println!("[{}] 업데이터가 이 판으로 바꿨습니다 — 같은 화면 자리에 다시 켭니다", ver); }
    let r = Root::find(given.clone(), remembered_root()).ok_or_else(|| match given {
        Some(g) => format!("{}: 포트폴리오 폴더가 아닙니다 (안에 「10_배치표 내보내기」와 「06_단계별_작업소스(jpg_psd_png_etc)」가 있어야 합니다)", g.display()),
        None => "포트폴리오 폴더를 찾지 못했습니다. 05 폴더의 bat로 켜거나 --폴더 \"C:\\Dev\\포트폴리오\" 처럼 알려 주세요".to_string(),
    })?;
    let (home, fp) = (pas_home(), inst::fingerprint(&r.root));
    let mut _lock = None;
    if take.is_some() {
        inst::acquire_later(home.clone(), fp.clone());
    } else {
        // 같은 폴더 · 같은 버전이 켜져 있으면 그 화면만. 막 켜지는 중이면 기다렸다가 그 화면
        let t0 = std::time::Instant::now();
        loop {
            let here: Vec<_> = running_all(FIRST_PORT).into_iter().filter(|x| x.2 == fp).collect();
            if let Some((p, _, _)) = here.iter().find(|x| x.1 == ver) {
                let url = format!("http://127.0.0.1:{}/", p);
                println!("[{}] 이미 켜져 있어 화면만 다시 띄웁니다: {}", ver, url);
                open_browser(&url);
                return Ok(());
            }
            if let Some((p, v, _)) = here.first() {
                println!("[{}] 다른 버전({})이 http://127.0.0.1:{}/ 에 켜져 있어 이 버전을 따로 켭니다 — 옛 버전 검은 창은 닫아도 됩니다", ver, v, p);
                break;
            }
            if let Some(l) = inst::acquire(&home, &fp) { _lock = l; break; }
            if t0.elapsed() > Duration::from_secs(120) { println!("[{}] 먼저 켠 PAS가 대답하지 않아 따로 켭니다", ver); break; }
            std::thread::sleep(Duration::from_millis(500));
        }
    }
    remember_root(&r.root);
    crate::openmark::touch(&r.exp); // 이제 문서를 골라 화면을 만듦 — 그 사이 AI가 바로 저장하지 않게
    println!("[{}] 포트폴리오 폴더: {}", ver, r.root.display());
    let mut notice = String::new();
    let mut old = String::new(); // 지난번 화면을 띄웠을 때: 화면이 알리고, 처음 저장할 때 한 번 물음
    let html = match sian {
        Some(h) => fs::read_to_string(&h).map_err(|e| format!("{}: {}", h.display(), e))?,
        None => {
            // v2.6.18 업데이트로 이어받을 때는 하던 작업이 딛고 있던 그 문서로 만들어, 화면이 자동 저장을 그대로 얹을 수 있게
            let (html, n, last) = first_page(&r, take.and_then(|_| resume_plan(&r.exp, &r.work)), ver)?;
            if last { old = n } else { notice = n }
            html
        }
    };
    let (l, port) = match take {
        Some(tp) => {
            // 옛 버전이 자리를 비울 때까지 (최대 30초) 기다림. 다른 자리로 가면 화면이 못 찾으므로 안 되면 멈춤 → 옛 버전이 되돌림
            let mut got = None;
            for _ in 0..120 { if let Ok(l) = TcpListener::bind(("127.0.0.1", tp)) { got = Some((l, tp)); break; } std::thread::sleep(Duration::from_millis(250)); }
            got.ok_or("화면 자리가 비지 않았습니다")?
        }
        None => {
            let (l, p) = inst::bind(&home, &fp, FIRST_PORT).ok_or("이 PC 주소에 빈 자리를 찾지 못했습니다")?;
            inst::remember(&home, &fp, p);
            (l, p)
        }
    };
    let tok = token();
    let dir = r.exp.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let srv = Server { port, token: tok.clone(), exp: r.exp.clone(), html: std::sync::Mutex::new(with_notice(inject(&html, &tok, &dir, &json!({"take": take.is_some(), "docT": newest_t(&r.exp), "old": old})), &notice).into_bytes()), ver: ver.to_string(), root: r.root.clone(), dirs: Root { root: r.root.clone(), src: r.src.clone(), work: r.work.clone(), exp: r.exp.clone(), out: r.out.clone() }, dir: dir.clone(), upd: std::sync::Mutex::new(None), swap: upd::State::default(), fp: fp.clone(), here: Here::default() };
    let url = format!("http://127.0.0.1:{}/", port);
    println!("[{}] 화면: {}", ver, url);
    println!("  저장 · 열기 · AI 제안 받기는 이 창이 맡습니다 (폴더: {}).", r.exp.display());
    println!("  PAS 화면을 닫으면 이 검은 창도 저절로 꺼집니다. 쓰는 동안에는 이 창을 닫지 마세요.");
    println!("  새 버전이 「05_프로그램 제작(GUI_EXE)\\_Update」에 들어오면 화면 왼쪽 아래에 알림이 뜹니다 — 끄지 않고 바꿀 수 있습니다.");
    if take.is_none() || port != take.unwrap_or(0) { open_browser(&url); }
    serve_upd(l, srv, take.is_some());
    Ok(())
}
/// 뒤쪽 처리 + 새 버전 지켜보기 (15초마다)
fn serve_upd(l: TcpListener, srv: Server, taken: bool) {
    let srv = Arc::new(srv);
    let h = srv.clone();
    std::thread::spawn(move || {
        let t0 = std::time::Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(500));
            // 새 버전으로 이어받았는데 화면이 그 사이 닫혔으면 2분 뒤 끔
            let orphan = taken && !h.here.seen.load(std::sync::atomic::Ordering::SeqCst) && t0.elapsed() > Duration::from_secs(120);
            if h.here.over(GRACE) || orphan { println!("[{}] PAS 화면이 닫혀 본체도 끕니다.", h.ver); std::process::exit(0); }
        }
    });
    let w = srv.clone();
    let me = Arc::new(upd::Me::now());
    let me2 = me.clone();
    std::thread::spawn(move || {
        loop {
            upd::prune(&w.root);
            let c = me2.as_ref().as_ref().and_then(|m| upd::find(&w.root, m));
            if let Ok(mut u) = w.upd.lock() {
                if c.as_ref().map(|x| &x.0) != u.as_ref().map(|x| &x.0) { if let Some(x) = &c { println!("[{}] 새 버전이 들어왔습니다: {} — 화면의 알림에서 「새 버전으로 바꾸기」", w.ver, x.0); } }
                *u = c;
            }
            std::thread::sleep(Duration::from_secs(15));
        }
    });
    let mut l = l;
    loop {
        if let Ok((c, _)) = l.accept() {
            let s2 = srv.clone();
            std::thread::spawn(move || s2.handle(c));
        }
        let Some(sw) = srv.swap.pending.lock().ok().and_then(|mut p| p.take()) else { continue };
        // 새 본체에 자리를 비워 주고, 대답하면 꺼짐. 아니면 되돌리고 다시 들음 (그동안 화면이 닫혀도 끄지 않음)
        let _hold = Busy::new(&srv.here);
        drop(l);
        if upd::watch(sw, me.as_ref().as_ref(), |id| ping(srv.port).map(|j| j["boot"].as_u64() == Some(id as u64)).unwrap_or(false)) {
            println!("[{}] 새 버전이 켜졌습니다. 이 창은 닫힙니다.", srv.ver);
            std::process::exit(0);
        }
        let msg = "새 버전이 켜지지 않아 원래 버전으로 되돌렸습니다. 작업은 그대로입니다.";
        println!("[{}] {}", srv.ver, msg);
        if let Ok(mut u) = srv.upd.lock() { *u = None; }
        l = loop {
            match TcpListener::bind(("127.0.0.1", srv.port)) { Ok(l) => break l, Err(_) => std::thread::sleep(Duration::from_millis(500)) }
        };
        if let Ok(mut e) = srv.swap.error.lock() { *e = Some(msg.into()); }
        srv.swap.busy.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}
