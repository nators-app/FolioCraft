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

/// 문서 폴더의 처음 값
pub const EXP: &str = "10_배치표 내보내기";
impl Root {
    /// 고른 폴더에 아직 문서가 없으면 원래 폴더의 문서로 켬 (빈 폴더를 골라 두고 저장하지 않은 채 껐을 때)
    fn docs_in(&self) -> PathBuf { let d = self.root.join(EXP); if self.exp != d && newest_t(&self.exp) == 0 { d } else { self.exp.clone() } }
    pub fn at(root: &Path) -> Root {
        Root {
            root: root.to_path_buf(),
            src: root.join("자료소스"),
            work: root.join("06_단계별_작업소스(jpg_psd_png_etc)"),
            exp: saved_exp(root).unwrap_or_else(|| root.join(EXP)),
            out: root.join("07_단계별_작업결과(jpg_psd_png_etc)").join("010_P-002_배치시안_화면"),
        }
    }
    fn looks_ok(p: &Path) -> bool { p.join("10_배치표 내보내기").is_dir() && p.join("06_단계별_작업소스(jpg_psd_png_etc)").is_dir() }
    /// 탐색기에서 문서를 눌렀을 때: 실행 파일이 든 폴더 → 쓰던 폴더. 지금 자리(= 누른 문서의 폴더)는 보지 않음
    fn mine(remembered: Option<PathBuf>) -> Option<Root> { std::env::current_exe().ok().and_then(|e| Self::above(&e)).or_else(|| remembered.filter(|r| Self::looks_ok(r)).map(|r| Root::at(&r))) }
    /// 이 문서가 들어 있는 포트폴리오 폴더
    pub fn above(p: &Path) -> Option<Root> { p.ancestors().skip(1).take(8).find(|a| Self::looks_ok(a)).map(Root::at) }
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

/// 파일을 고친 때 (밀리초)
pub(crate) fn millis(p: &Path) -> u64 { fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0) }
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
        Some("json") | Some("folc") => "application/json; charset=utf-8", Some("html") => "text/html; charset=utf-8", Some("png") => "image/png",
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
    let (p, q) = target.split_once('?').unwrap_or((&target, ""));
    // 내보내기는 오는 대로 쓰므로(메모리에 쌓지 않음) 그림이 많은 문서도 받음
    if len as u64 > if p == OUT { 8 << 30 } else { 512 << 20 } { return None; }
    Some((Req { method, path: pct_decode(p), q: query(q), headers, body: vec![] }, len, r))
}
const OUT: &str = "/api/link-out";
/// 오는 대로 읽는 몸. 적힌 길이보다 일찍 끊기면 잘못으로 알림
struct Body<'a> { r: &'a mut BufReader<TcpStream>, left: usize }
impl Read for Body<'_> { fn read(&mut self, o: &mut [u8]) -> std::io::Result<usize> { let b = self.fill_buf()?; let n = b.len().min(o.len()); o[..n].copy_from_slice(&b[..n]); self.consume(n); Ok(n) } }
impl BufRead for Body<'_> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> { if self.left == 0 { return Ok(&[]); } let b = self.r.fill_buf()?; if b.is_empty() { return Err(std::io::ErrorKind::UnexpectedEof.into()); } let n = b.len().min(self.left); Ok(&b[..n]) }
    fn consume(&mut self, n: usize) { self.left -= n; self.r.consume(n); }
}
/// 몸: 온 만큼만 늘려 가며 읽음 (적힌 길이를 미리 잡지 않음)
fn read_body(r: &mut BufReader<TcpStream>, len: usize) -> Option<Vec<u8>> {
    let mut body = vec![];
    r.take(len as u64).read_to_end(&mut body).ok()?;
    if body.len() == len { Some(body) } else { None }
}
fn send(s: &mut TcpStream, code: u16, ctype: &str, body: &[u8]) { send_as(s, code, ctype, body, "no-store") }
fn send_as(s: &mut TcpStream, code: u16, ctype: &str, body: &[u8], cache: &str) {
    let reason = match code { 200 => "OK", 400 => "Bad Request", 403 => "Forbidden", 404 => "Not Found", 409 => "Conflict", 405 => "Method Not Allowed", _ => "Error" };
    let head = format!("HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: {}\r\nX-Content-Type-Options: nosniff\r\n{}Connection: close\r\n\r\n", code, reason, ctype, body.len(), cache, if ctype.starts_with("text/html") { csp(body) } else { String::new() });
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

pub struct Server { pub port: u16, pub token: String,
    /// 문서 폴더 (v2.6.26 「폴더 바꾸기」로 쓰는 중에 바뀜) · 그 전에 쓰던 폴더들(그림을 거기서 가져옴)
    pub at: std::sync::RwLock<PathBuf>, pub olds: std::sync::Mutex<Vec<PathBuf>>, pub html: std::sync::Mutex<Vec<u8>>, pub ver: String, pub root: PathBuf,
    /// v2.6.14 문서 바꿔 열기 · 페이지 차례: 화면을 새로 만들 때 쓰는 폴더들 · 화면에 넣을 다리 이름
    pub dirs: Root,
    /// v2.6.13 업데이터: 90 폴더에 들어온 새 실행 파일 (보이는 이름, 길)
    pub upd: std::sync::Mutex<Option<(String, PathBuf)>>,
    /// v2.6.20 바꾸는 중 · 실패 까닭 · 이 폴더의 지문
    pub swap: upd::State, pub fp: String,
    /// v2.6.14 화면이 떠 있는지: 화면마다 이어 둔 줄 수 · 마지막으로 줄이 끊긴 때 · 지금 하는 일(저장 등) 수
    pub here: Here,
    /// v2.6.23 AI의 눈과 손 (hub.rs)
    pub hub: Arc<crate::hub::Hub> }

/// v2.6.14 「PAS 화면을 닫으면 검은 창도 꺼짐」 (작가 12-24).
/// 화면은 /api/here 줄 하나를 붙들고 있음 — 창을 닫으면 줄이 끊기므로 창을 줄여 두거나 오래 가만히 두어도 꺼지지 않음.
#[derive(Default)]
pub struct Here { pub live: std::sync::atomic::AtomicUsize, pub seen: std::sync::atomic::AtomicBool, pub busy: std::sync::atomic::AtomicUsize, pub gone: std::sync::Mutex<Option<std::time::Instant>> }
/// 새로고침 · 새 버전으로 바꾸기 때 화면이 잠깐 사라지는 동안 기다리는 시간
const GRACE: Duration = Duration::from_secs(8);
impl Here {
    fn enter(&self) { use std::sync::atomic::Ordering::SeqCst; self.live.fetch_add(1, SeqCst); self.seen.store(true, SeqCst); if let Ok(mut g) = self.gone.lock() { *g = None; } }
    fn leave(&self) { use std::sync::atomic::Ordering::SeqCst; if self.live.fetch_sub(1, SeqCst) == 1 { if let Ok(mut g) = self.gone.lock() { *g = Some(std::time::Instant::now()); } } }
    /// 화면이 없는 지금부터 다시 셈하되 새 창이 뜰 틈(20초)을 더 줌
    fn wait_more(&self) { if let Ok(mut g) = self.gone.lock() { if g.is_some() { let t = std::time::Instant::now(); *g = Some(t.checked_add(Duration::from_secs(20)).unwrap_or(t)); } } }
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
    pub fn exp(&self) -> PathBuf { self.at.read().unwrap_or_else(|e| e.into_inner()).clone() }
    fn dir_name(&self) -> String { self.exp().file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| self.exp().to_string_lossy().to_string()) }
    fn handle(&self, mut s: TcpStream) {
        let _ = s.set_read_timeout(Some(Duration::from_secs(60)));
        let Some((mut r, len, mut reader)) = read_req(&mut s) else { return };
        // 이 PC 주소로 부른 것만 (다른 이름으로 우회해 들어오는 것 막기)
        let host = r.h("host");
        let ok_host = [format!("127.0.0.1:{}", self.port), format!("localhost:{}", self.port)];
        if !ok_host.iter().any(|h| h == host) { return send(&mut s, 403, "text/plain; charset=utf-8", "host".as_bytes()); }
        if r.path == "/api/ping" {
            // 막 닫힌 화면을 다시 켜는 중: 새 화면이 붙기 전에 꺼지지 않게 잠깐 더 기다림
            if r.h("x-pas-start") == "1" { self.here.wait_more(); }
            let up = self.upd.lock().ok().and_then(|u| u.as_ref().map(|x| x.0.clone()));
            return send_json(&mut s, 200, &json!({"ok": true, "sign": SIGN, "ver": self.ver, "dir": self.dir_name(), "update": up, "boot": std::process::id(), "root": self.fp, "updateError": self.swap.error.lock().ok().and_then(|e| e.clone())}));
        }
        if r.method == "GET" && (r.path == "/" || r.path == "/index.html") { let h = self.html.lock().map(|h| h.clone()).unwrap_or_default(); return send(&mut s, 200, "text/html; charset=utf-8", &h); }
        // 이 화면이 부른 것만: 다른 웹 페이지가 그림 태그로 부르면 브라우저가 붙이는 표로 알아봄
        if r.method == "GET" && (r.path == "/pas.wasm" || r.path.starts_with("/img/")) {
            if !matches!(r.h("sec-fetch-site"), "" | "same-origin" | "none") { return send(&mut s, 403, "text/plain", b""); }
            const KEEP: &str = "private, max-age=31536000, immutable"; // 이름에 지문이 들어 있어 내용이 바뀌면 이름도 바뀜
            if r.path == "/pas.wasm" { return send_as(&mut s, 200, "application/wasm", crate::sian_build::wasm(), KEEP); }
            let Some(p) = crate::lite::find_pic(&r.path[5..]) else { return send(&mut s, 404, "text/plain", b"") };
            return match p.read() { Ok((k, b)) => send_as(&mut s, 200, &format!("image/{}", k), &b, KEEP), Err(e) => { println!("  그림을 읽지 못했습니다: {} — {}", p.path.display(), e); send(&mut s, 404, "text/plain", b"") } };
        }
        if r.path == "/favicon.ico" { return send(&mut s, 404, "text/plain", b""); }
        if !r.path.starts_with("/api/") { return send(&mut s, 404, "text/plain; charset=utf-8", "없음".as_bytes()); }
        // v2.6.23 AI(pas mcp)용 주소: 화면 표가 아니라 AI용 열쇠로만
        if r.path.starts_with("/api/agent/") {
            // 몸은 열쇠가 맞을 때만 읽음 (1MB까지)
            if inst::same(r.h("x-pas-agent"), &self.hub.key) { if len > 1 << 20 { return send_json(&mut s, 400, &json!({"까닭": "너무 큽니다"})); } match read_body(&mut reader, len) { Some(b) => r.body = b, None => return } }
            let (c, v) = crate::hub::agent(&self.hub, &r.method, &r.path, r.h("x-pas-agent"), r.h("origin"), &|k| qget(&r.q, k).to_string(), &r.body);
            return send_json(&mut s, c, &v);
        }
        // 화면의 웹소켓: 머리말을 못 달아 표를 주소에 실음 → Origin도 이 주소여야 함
        if r.path == "/api/live" {
            let o = r.h("origin");
            if !inst::same(qget(&r.q, "t"), &self.token) || !ok_host.iter().any(|h| o == format!("http://{}", h)) { return send(&mut s, 403, "text/plain", b"token"); }
            let k = r.h("sec-websocket-key").to_string();
            self.here.enter(); self.hub.window(s, &k); self.gone();
            return;
        }
        // 둘째로 켜진 PAS가 탐색기에서 누른 문서를 넘김 (shellopen.rs — 따로 만든 열쇠로만)
        if r.path == "/api/shell-open" {
            if !crate::shellopen::allowed(&r.method, r.h("x-pas-shell"), r.h("origin"), r.h("sec-fetch-site"), len) { return send(&mut s, 403, "text/plain", b"key"); }
            let _busy = Busy::new(&self.here);
            // 막 닫힌 화면이면 새 화면이 붙을 때까지 꺼지지 않게
            self.here.wait_more();
            let Some(b) = read_body(&mut reader, len) else { return };
            return match crate::shellopen::receive(&b) { Ok(()) => { let on = self.hub.nudge(&json!({"꼴": "밖에서열기"})); send_json(&mut s, 200, &json!({"ok": true, "화면": on})) } Err(e) => send_json(&mut s, 400, &json!({"까닭": e})) };
        }
        // 파일 다리는 화면이 받은 표만 (다른 웹 페이지가 몰래 부르지 못하게)
        if !inst::same(r.h("x-pas-token"), &self.token) { return send(&mut s, 403, "text/plain; charset=utf-8", "token".as_bytes()); }
        if r.path == "/api/here" { return self.stay(s); }
        let _busy = Busy::new(&self.here);
        let res = if r.method == "POST" && r.path == OUT {
            let mut b = Body { r: &mut reader, left: len };
            let x = crate::interop::job::make(&self.exp(), &self.dir_name(), qget(&r.q, "name"), qget(&r.q, "kind"), qget(&r.q, "live") == "1", qget(&r.q, "out"), &mut b).map(Reply::Json);
            let _ = std::io::copy(&mut b, &mut std::io::sink()); x // 그만두었어도 남은 몸을 받아야 화면이 답을 읽음
        } else { match read_body(&mut reader, len) { Some(b) => r.body = b, None => return } self.api(&r) };
        if r.path == "/api/write" && res.is_ok() { if let Some(p) = safe_join(&self.exp(), qget(&r.q, "path")) { self.hub.wrote(&p); } }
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
        self.here.enter(); crate::winlink::screen_on();
        crate::openmark::touch(&self.exp());
        let mut said = std::time::Instant::now();
        let mut b = [0u8; 16];
        loop {
            if said.elapsed() > Duration::from_secs(10) { crate::openmark::touch(&self.exp()); said = std::time::Instant::now(); }
            // 읽기가 0이면 화면이 줄을 놓은 것 (바로 앎), 시간이 다 되면 점 하나 보내 봄
            match s.read(&mut b) {
                Ok(0) => break,
                Ok(_) => {}
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => { if s.write_all(b"1\r\n.\r\n").is_err() { break; } }
                Err(_) => break,
            }
        }
        self.gone();
    }
    /// 화면의 줄 하나가 끊김. 화면 하나가 줄을 둘(여기 · 웹소켓) 쓰고 어느 쪽이 먼저 끊길지 모르므로, 마지막에 끊긴 쪽이 「열려 있음」 표시를 지움
    fn gone(&self) {
        let none = || self.here.live.load(std::sync::atomic::Ordering::SeqCst) == 0;
        self.here.leave();
        if none() { crate::openmark::clear(&self.exp()); if !none() { crate::openmark::touch(&self.exp()); } } // 지우는 사이 새 화면이 붙었으면 다시 적음
    }
    /// 문서를 굳히고 페이지 차례를 고쳐 새 이름으로 저장 → (새 문서, 한 일)
    fn arrange(&self, p: &Path, list: &[Value]) -> Result<(PathBuf, String), String> {
        let v = crate::sian_build::read_json(p)?;
        let pas = v.get("PAS문서").is_some();
        let (mut plan, mut set, pics, log, ver) = if pas {
            let k = (v["통합정보"].clone(), v["그림"].clone(), v["기록"].clone(), v["판번호"].as_i64().unwrap_or(0));
            let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_default();
            (pas_core::bake::bake_open(&crate::sian_build::open_pas(v, &self.dirs.src, &dir)?), k.0, k.1, k.2, k.3)
        } else { (v, Value::Null, json!({}), json!([]), 0) };
        let from = plan.clone();
        let mut msg = pas_core::pages::arrange(&mut plan, list)?;
        // 새 빈 페이지에도 공통 머리말 선
        let fresh: Vec<usize> = list.iter().enumerate().filter(|(_, x)| x["빈"].is_u64()).map(|(i, _)| i).collect();
        pas_core::pages::give_head_lines(&mut plan, &from, &fresh);
        let toc = pas_core::toc::said(&pas_core::toc::fix_plan(&mut plan, &set)); // 목차 번호도 새 차례로 (12-07)
        if !toc.is_empty() { msg += &format!(" · {}", toc); }
        pas_core::pages::recount(&mut set, &from, &plan);
        // 굳히면서 그림 길이 「그림/x」로 바뀌었으므로 그림 지도도 그 이름으로
        let mut gm = serde_json::Map::new();
        if let Some(o) = pics.as_object() { for t in o.values().filter_map(|t| t.as_str()) { gm.insert(t.into(), json!(t)); } }
        let stem = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let mut stem = pas_core::docname::stem(&stem).to_string();
        if let Some(i) = stem.rfind('_') { let t = &stem[i + 1..]; if t.len() >= 13 && t.chars().all(|c| c.is_ascii_digit() || c == '-') { stem.truncate(i); } }
        let out = loop {
            let now = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
            let f = self.exp().join(format!("{}_{}{}", stem, now, pas_core::docname::EXT));
            if !f.exists() { break f; }
            std::thread::sleep(Duration::from_millis(300));
        };
        let now = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
        // 그림의 보이는 범위는 배치표가 아니라 편집에 (줄인 그림의 크기가 남게)
        let views = pas_core::unbake::take_views(&mut plan);
        let mut ed = pas_core::doc::fresh_edit(&plan);
        ed["view"] = views.into();
        let doc = json!({"PAS문서": 1, "판번호": ver + 1, "편집": ed, "만든때": now, "고친때": now, "배치표": plan, "통합정보": set, "그림": gm, "기록": log});
        let tmp = out.with_extension("쓰는중");
        fs::write(&tmp, doc.to_string()).and_then(|_| fs::rename(&tmp, &out)).map_err(|e| e.to_string())?;
        Ok((out, msg))
    }
    fn dir_now(&self) -> Value { let p = self.exp(); json!({"이름": self.dir_name(), "길": p.to_string_lossy(), "처음": p == self.root.join(EXP), "있음": p.is_dir()}) }
    /// 문서 폴더를 바꿈: 쓸 수 있는지 보고 → 지금부터 저장 · 불러오기 · 제안 · 자동 저장이 모두 그 폴더. 다음에 켤 때도
    fn move_to(&self, to: &Path) -> Result<(), String> {
        let to = PathBuf::from(to.to_string_lossy().trim_start_matches(r"\\?\").to_string());
        if !to.is_dir() { return Err(format!("폴더가 없습니다: {}", to.display())); }
        let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        if real(&to).starts_with(real(&self.dirs.src)) { return Err("「자료소스」는 원본 폴더라 저장할 폴더로 고를 수 없습니다. 다른 폴더를 골라 주세요".into()); }
        let old = self.exp(); if real(&old) == real(&to) { return Ok(()); }
        let t = to.join(format!(".PAS_쓰기확인_{}", std::process::id()));
        fs::write(&t, "").map_err(|e| format!("이 폴더에는 저장할 수 없습니다. {}", crate::fsname::why(&e, &to)))?; let _ = fs::remove_file(&t);
        if let Ok(mut l) = self.olds.lock() { l.retain(|x| *x != old && *x != to); l.insert(0, old.clone()); }
        *self.at.write().unwrap_or_else(|e| e.into_inner()) = to.clone();
        crate::openmark::clear(&old); crate::openmark::touch(&to); self.hub.set_exp(&to);
        // 이 화면을 새로고침해도 새 폴더 이름이 보이게
        if let Ok(mut h) = self.html.lock() { let s = String::from_utf8_lossy(&h).into_owned(); if let Some(i) = s.find("window.__pasDir=") { if let Some(j) = s[i..].find(";window.__pasResume") { *h = format!("{}window.__pasDir={}{}", &s[..i], Value::from(self.dir_name()), &s[i + j..]).into_bytes(); } } }
        let base = to == self.root.join(EXP);
        remember_with(|v| if base { if let Some(o) = v.as_object_mut() { o.remove(SAVED); } } else { v[SAVED] = json!({"포트폴리오": self.root.to_string_lossy(), "길": to.to_string_lossy()}); });
        println!("[{}] 문서 폴더를 바꿨습니다: {}", self.ver, to.display());
        Ok(())
    }
    /// 앞서 쓰던 폴더에 있는 그림
    fn old_pic(&self, rel: &str) -> Option<PathBuf> {
        if !rel.replace('\\', "/").split('/').next().map(|d| d == "그림" || d == "추가그림").unwrap_or(false) { return None; }
        self.olds.lock().ok()?.iter().filter_map(|d| safe_join(d, rel)).find(|p| p.is_file())
    }
    /// 다른 폴더에 저장할 때: 문서가 가리키는 「그림/…」 가운데 새 폴더에 없는 것을 앞 폴더에서 복사해 옴 (문서와 그림이 늘 함께 있게)
    fn carry(&self, doc: &[u8], to: &Path) {
        if self.olds.lock().map(|l| l.is_empty()).unwrap_or(true) { return; }
        let (Some(dir), Ok(v)) = (to.parent(), serde_json::from_slice::<Value>(doc)) else { return };
        fn walk(v: &Value, o: &mut std::collections::BTreeSet<String>) { match v { Value::String(s) if s.len() < 400 && (s.starts_with("그림/") || s.starts_with("추가그림/")) => { o.insert(s.clone()); } Value::Array(a) => a.iter().for_each(|x| walk(x, o)), Value::Object(m) => m.values().for_each(|x| walk(x, o)), _ => {} } }
        let mut l = Default::default(); walk(&v, &mut l);
        for rel in l {
            let Some(p) = safe_join(dir, &rel).filter(|p| !p.exists()) else { continue };
            let Some(from) = self.old_pic(&rel) else { continue };
            if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); }
            if let Err(e) = fs::copy(&from, &p) { println!("  그림을 새 폴더로 복사하지 못했습니다: {} — {}", from.display(), e); }
        }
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
        if r.path.starts_with("/api/chat/") { return crate::chat::api(&r.method, &r.path, &r.q, &r.body).map(Reply::Json); }
        match (r.method.as_str(), r.path.as_str()) {
            ("GET", "/api/list") => {
                let d = safe_join(&self.exp(), qget(&r.q, "sub")).ok_or_else(|| bad("길"))?;
                let ext = qget(&r.q, "ext").to_lowercase();
                let mut out = vec![];
                // 폴더가 아직 없으면 빈 목록. 있는데 못 읽은 것은 비었다고 하지 않음 (자동 저장이 빈 칸인 줄 알고 덮지 않게)
                let rd = match fs::read_dir(&d) { Ok(rd) => Some(rd), Err(e) if e.kind() == std::io::ErrorKind::NotFound => None, Err(e) => return Err((500, crate::fsname::why(&e, &d))) };
                if let Some(rd) = rd {
                    for e in rd.flatten() {
                        let Ok(m) = e.metadata() else { continue };
                        if !m.is_file() { continue; }
                        let n = e.file_name().to_string_lossy().to_string();
                        if !ext.is_empty() && { let l = n.to_lowercase(); !ext.split(',').any(|x| l.ends_with(x)) } { continue; }
                        out.push(json!({"name": n, "t": millis(&e.path()), "size": m.len()}));
                    }
                }
                Ok(Reply::Json(Value::Array(out)))
            }
            ("GET", "/api/auto-info") => {
                let k: u32 = qget(&r.q, "k").parse().map_err(|_| bad("칸"))?;
                crate::autoinfo::of(&self.exp().join("자동저장").join(format!("자동저장_{}.json", k))).map(Reply::Json).ok_or((404, "없음".into()))
            }
            ("GET", "/api/read") => {
                let p = safe_join(&self.exp(), qget(&r.q, "path")).ok_or_else(|| bad("길"))?;
                let b = fs::read(&p).or_else(|e| self.old_pic(qget(&r.q, "path")).map(fs::read).unwrap_or(Err(e))).map_err(|_| (404u16, "없음".to_string()))?;
                // 문서를 큰 도형은 이름만으로 (화면의 readDoc)
                if qget(&r.q, "refs") == "1" {
                    let mut v: Value = serde_json::from_slice(b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&b)).map_err(|e| (400u16, e.to_string()))?;
                    crate::lite::collapse(&mut v);
                    return Ok(Reply::Bytes("application/json; charset=utf-8", v.to_string().into_bytes()));
                }
                Ok(Reply::Bytes(mime(&p), b))
            }
            ("POST", "/api/write") => {
                let rel = qget(&r.q, "path");
                if rel.is_empty() { return Err(bad("길")); }
                let p = safe_join(&self.exp(), rel).ok_or_else(|| bad("길"))?;
                // new=1: 새 이름으로 저장. 다른 창이 같은 이름으로 먼저 썼으면 덮지 않음 (보고 쓰는 사이에 끼어들지 못하게 하나씩)
                static NEW: std::sync::Mutex<()> = std::sync::Mutex::new(());
                let _one = if qget(&r.q, "new") == "1" { let g = NEW.lock().unwrap_or_else(|e| e.into_inner()); if p.exists() { return Err((412, "같은 이름의 문서가 이미 있습니다".into())); } Some(g) } else { None };
                // auto=1: 자동 저장. 화면이 목록에서 본 때(was, 0 = 빈 칸)와 다르면 덮지 않고, 쓴 뒤에는 그 폴더에서 가장 새것이 되게
                static AUTO: std::sync::Mutex<()> = std::sync::Mutex::new(());
                let auto = qget(&r.q, "auto") == "1";
                let _turn = if auto { let g = AUTO.lock().unwrap_or_else(|e| e.into_inner()); if !crate::autoinfo::still(&p, qget(&r.q, "was").parse().unwrap_or(0)) { return Err((412, "그사이 다른 창이 이 칸에 썼습니다".into())); } Some(g) } else { None };
                if let Some(d) = p.parent() { fs::create_dir_all(d).map_err(|e| (500u16, crate::fsname::why(&e, d)))?; }
                if pas_core::docname::is_json(rel) {
                    // 화면이 이름만 보낸 큰 도형의 알맹이를 넣어 씀 (문서 형식은 예전 그대로). 하나라도 모르면 쓰지 않음
                    let mut o = Vec::with_capacity(r.body.len());
                    crate::lite::expand(&r.body, &mut o, false).map_err(|e| (500u16, e.to_string()))?.map_err(|h| (409u16, format!("도형 알맹이가 없습니다: {}", h)))?;
                    if pas_core::docname::is_doc(rel) { self.carry(&o, &p); }
                    inst::write_atomic(&p, &o).map_err(|e| (500u16, crate::fsname::why(&e, &p)))?;
                } else { inst::write_atomic(&p, &r.body).map_err(|e| (500u16, crate::fsname::why(&e, &p)))?; }
                if auto { crate::autoinfo::newest(&p); }
                Ok(Reply::Json(json!({"ok": true, "t": millis(&p)})))
            }
            ("GET", "/api/blob") => crate::lite::svg(qget(&r.q, "h")).map(|s| Reply::Bytes("text/plain; charset=utf-8", s.as_bytes().to_vec())).ok_or((404u16, "없음".to_string())),
            ("POST", "/api/base-sig") => {
                let t = std::str::from_utf8(&r.body).map_err(|_| bad("배치표"))?;
                crate::lite::screen_sig(t).map(|s| Reply::Bytes("text/plain", s.into_bytes())).ok_or((404u16, "없음".to_string()))
            }
            // v2.6.26 문서 폴더: 지금 자리 보기 · 윈도우 폴더 창으로 바꾸기 (to=처음 = 원래 폴더로)
            ("GET", "/api/dir") => Ok(Reply::Json(self.dir_now())),
            ("POST", "/api/dir") => {
                let base = self.root.join(EXP);
                let to = if qget(&r.q, "to") == "처음" { Some(base) } else { crate::winsys::pick_dir("PAS 문서를 저장할 폴더", &self.exp()).map_err(|e| (409u16, e))? };
                if let Some(p) = to { self.move_to(&p).map_err(|e| (400u16, e))?; let mut v = self.dir_now(); v["바뀜"] = json!(true); return Ok(Reply::Json(v)); }
                Ok(Reply::Json(self.dir_now()))
            }
            ("POST", "/api/blob-miss") => { let l: Vec<Value> = serde_json::from_slice(&r.body).map_err(|_| bad("목록"))?; Ok(Reply::Json(json!(crate::lite::missing(&l)))) }
            ("POST", "/api/move") => {
                let from = safe_join(&self.exp(), qget(&r.q, "path")).ok_or_else(|| bad("길"))?;
                let to_dir = safe_join(&self.exp(), qget(&r.q, "to")).ok_or_else(|| bad("길"))?;
                let name = from.file_name().ok_or_else(|| bad("길"))?.to_owned();
                fs::create_dir_all(&to_dir).map_err(|e| (500u16, crate::fsname::why(&e, &to_dir)))?;
                let dst = to_dir.join(name);
                if fs::rename(&from, &dst).is_err() {
                    fs::copy(&from, &dst).map_err(|e| (500u16, crate::fsname::why(&e, &from)))?;
                    fs::remove_file(&from).map_err(|e| (500u16, crate::fsname::why(&e, &from)))?;
                }
                Ok(Reply::Json(json!({"ok": true})))
            }
            // v2.6.14 10 폴더의 문서를 바탕으로 화면을 새로 만듦. 몸에 페이지 차례 목록이 있으면 그대로 고친 새 문서를 저장해 그것으로 (옛 문서는 그대로 남음)
            ("POST", "/api/open") => {
                let rel = qget(&r.q, "path");
                let p = safe_join(&self.exp(), rel).filter(|p| p.is_file()).ok_or((404u16, "그 문서가 없습니다".to_string()))?;
                let list: Value = if r.body.is_empty() { Value::Null } else { serde_json::from_slice(&r.body).map_err(|_| bad("목록"))? };
                let e5 = |e: String| (500u16, e);
                let (path, msg) = match list.as_array() { Some(l) => self.arrange(&p, l).map_err(e5)?, None => (p, String::new()) };
                let html = build_safe(&self.dirs, &path).map_err(e5)?;
                *self.html.lock().map_err(|_| (500u16, "화면".to_string()))? = inject(&html, &self.token, &self.dir_name(), &Value::Null).into_bytes();
                let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                println!("[{}] 문서를 바꿔 엽니다: {} {}", self.ver, name, msg);
                Ok(Reply::Json(json!({"ok": true, "name": name, "msg": msg})))
            }
            // 시작 화면의 최근 문서
            ("GET", "/api/recent") => Ok(Reply::Json(crate::recent::list(&self.exp()))),
            // 문서가 없는 폴더의 첫 화면: 이름이 없으면 새 문서, 있으면 화면에서 고른 문서(몸)를 가져와 그것으로 화면을 만듦
            ("POST", "/api/first") => {
                let had: Vec<PathBuf> = fs::read_dir(&self.exp()).into_iter().flatten().flatten().map(|e| e.path()).collect();
                let given = qget(&r.q, "name");
                let (name, notes) = if given.is_empty() { let spec: Value = if r.body.is_empty() { Value::Null } else { serde_json::from_slice(&r.body).map_err(|_| bad("새 문서 값"))? }; (crate::firstpage::make(&self.exp(), &spec).map_err(|e| (400u16, format!("새 문서를 만들지 못했습니다. {}", e)))?, vec![]) } else { crate::firstpage::bring(&self.exp(), given, &r.body).map_err(|e| (400u16, format!("문서를 열지 못했습니다. {}", e)))? };
                let p = self.exp().join(&name);
                // 열지 못하는 문서면 방금 가져온 것만 도로 치움 (다음에 켤 때 막히지 않게)
                let html = build_safe(&self.dirs, &p).map_err(|e| { if !had.contains(&p) { let _ = fs::remove_file(&p); } (500u16, format!("문서를 열지 못했습니다. {}", e)) })?;
                *self.html.lock().map_err(|_| (500u16, "화면".to_string()))? = with_notice(inject(&html, &self.token, &self.dir_name(), &Value::Null), &notes.join("\n")).into_bytes();
                println!("[{}] 첫 문서: {}", self.ver, name);
                Ok(Reply::Json(json!({"ok": true, "name": name})))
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
                crate::pdfjob::make(&self.exp(), &self.dir_name(), qget(&r.q, "name"), (mm("w", 297.0), mm("h", 210.0)), &r.body).map(Reply::Json)
            }
            // v2.6.26 파워포인트 · 인디자인 · SVG (취소 · 어디까지는 PDF와 같은 길)
            ("GET", "/api/link-js") => Ok(Reply::Json(json!(crate::interop::walk()))),
            ("GET", "/api/pdf") => Ok(Reply::Json(json!({"말": crate::pdfjob::now()}))),
            ("POST", "/api/pdf-stop") => { crate::pdfjob::stop(); Ok(Reply::Json(json!({"ok": true}))) }
            ("POST", "/api/pdf-open") => {
                let p = safe_join(&self.exp(), qget(&r.q, "path")).filter(|p| p.is_file() && p.extension().map(|e| ["pdf", "pptx", "idml", "svg"].iter().any(|x| e == *x)).unwrap_or(false)).ok_or((404u16, "그 파일이 없습니다".to_string()))?;
                crate::pdfjob::open(&p, qget(&r.q, "what") == "dir").map_err(|e| (500u16, e.to_string()))?;
                Ok(Reply::Json(json!({"ok": true})))
            }
            // 23 저장한 문서를 탐색기에서 골라 보임 (내보내기 폴더 안의 것만 · 그 파일이 없으면 폴더만)
            ("POST", "/api/reveal") => {
                match Some(qget(&r.q, "id")).filter(|n| !n.is_empty()).and_then(|n| safe_join(&self.exp(), n)).filter(|p| p.is_file()) { Some(p) => crate::winsys::reveal(&p), None => crate::winsys::open_dir(&self.exp()) }.map_err(|e| (500u16, e.to_string()))?;
                Ok(Reply::Json(json!({"ok": true})))
            }
            // 파일 메뉴 「패키지 만들기」 (고른 폴더 안의 새 폴더에만 씀)
            (m, p) if p.starts_with("/api/pack/") => crate::package::api(m, p, &|k| qget(&r.q, k).to_string(), &self.exp(), &self.dirs.src, &|x| self.old_pic(x), &r.body).map(Reply::Json),
            // v2.6.28 데이터 지도(읽기만) · 프로젝트 기억(문서 폴더 「기억」에만 씀)
            ("POST", "/api/map") | ("POST", "/api/mem") => crate::mapfs::api(&r.path, &self.exp(), &self.dirs.src, &r.body).map(Reply::Json).map_err(|e| (400u16, e)),
            // v2.6.24 그림에서 나눈 칸을 프리셋 폴더에
            ("POST", "/api/layout-save") => {
                let v: Value = serde_json::from_slice(&r.body).map_err(|_| bad("칸 목록"))?;
                let dir = crate::preset_io::find_dir(&self.dirs.work).ok_or((404u16, "칸 프리셋 폴더를 찾지 못했습니다".to_string()))?;
                crate::imgcut::save(&dir, &v["cells"], v["name"].as_str().unwrap_or("")).map(|p| Reply::Json(json!({"ok": true, "preset": p}))).map_err(|e| (500u16, e))
            }
            // 이 PC에 깔린 글꼴 이름 (설정 · 글꼴 더 보기)
            ("GET", "/api/fonts") => Ok(Reply::Json(crate::fonts::list())),
            // v2.6.21 화면 설정 (패널 모양 · 밝기 …) — 이 PC에만
            // 설정 창 「저장」: 설정과 기억의 자리
            ("GET", "/api/home") => { let p = crate::natdir::place(); let bad: Vec<String> = [crate::natdir::SET, crate::natdir::AI].iter().filter_map(|n| crate::natdir::read(&crate::natdir::file(n)?).err()).collect(); Ok(Reply::Json(json!({"됨": p.at.is_some(), "길": p.at.as_ref().or(p.want.as_ref()).map(|d| d.display().to_string()), "까닭": p.why, "바꿈": p.moved, "옛길": pas_home().display().to_string(), "깨짐": bad.join("\n")}))) }
            ("POST", "/api/home/dir") => {
                let to = if qget(&r.q, "id") == "처음" { None } else { match crate::winsys::pick_dir("Nators-app 폴더를 둘 곳", crate::natdir::place().at.as_deref().unwrap_or(&self.root)).map_err(|e| (409u16, e))? { Some(d) => Some(d), None => return Ok(Reply::Json(json!({"취소": true}))) } };
                let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
                if to.as_ref().map(|d| real(d).starts_with(real(&self.dirs.src))).unwrap_or(false) { return Err((400, "「자료소스」는 원본 폴더라 고를 수 없습니다. 다른 폴더를 골라 주세요.".into())); }
                let (at, kept) = crate::natdir::change(to.as_deref(), &pas_home()).map_err(|e| (400u16, e))?;
                println!("[{}] 설정과 기억의 자리를 바꿨습니다: {}", self.ver, at.display());
                Ok(Reply::Json(json!({"길": at.display().to_string(), "그대로": kept})))
            }
            ("POST", "/api/home/open") => { crate::winsys::open_dir(crate::natdir::place().at.as_deref().unwrap_or(&pas_home())).map_err(|e| (500u16, e.to_string()))?; Ok(Reply::Json(json!({"ok": true}))) }
            ("POST", "/api/ui") => { ui_store(&r.body).map_err(|e| (400u16, e))?; Ok(Reply::Json(json!({"ok": true}))) }
            ("GET", "/api/skin") => crate::uiset::pic(&skin_home(), qget(&r.q, "id")).map(|(t, b)| Reply::Bytes(t, b)).ok_or((404u16, "없음".to_string())),
            ("POST", "/api/skin") => { crate::uiset::put_pic(&skin_home(), qget(&r.q, "id"), &r.body).map_err(|e| (if e == crate::uiset::FULL { 413u16 } else { 400 }, e))?; Ok(Reply::Json(json!({"ok": true}))) }
            // 설정 창의 「지금 확인」: 바로 한 번 _Update 를 봄
            ("GET", "/api/update") => {
                let found = me().and_then(|m| upd::find(&self.root, m));
                if !self.swap.busy.load(std::sync::atomic::Ordering::SeqCst) { if let Ok(mut u) = self.upd.lock() { *u = found.clone(); } }
                Ok(Reply::Json(crate::report::versions(&self.root, found.as_ref().map(|x| x.0.as_str()))))
            }
            (m, p) if m == "POST" && p.starts_with("/api/report/") => crate::report::api(p, &r.body, &self.root, &self.exp()).map(Reply::Json),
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
            // 탐색기에서 온 문서 · 윈도우 연결 설정
            (m, p) if p == "/api/shell" || p.starts_with("/api/shell/") => crate::shellopen::api(m, &p["/api/shell".len()..], qget(&r.q, "id"), &self.exp()).map(|g| match g { crate::shellopen::Got::Json(v) => Reply::Json(v), crate::shellopen::Got::Bytes(b) => Reply::Bytes("application/octet-stream", b) }),
            (m, "/api/win") => crate::winlink::api(m, &r.body, &self.ver).map(Reply::Json).map_err(|e| (400u16, e)),
            // AI 연결 (MCP 등록) — 화면은 앱 id 만 보냄
            (m, p) if p.starts_with("/api/ai/") => {
                let e = crate::aiapps::Env::real(&self.ver, Some(self.root.clone()));
                crate::aiapps::api(&e, m, &p["/api/ai/".len()..], qget(&r.q, "id")).map(Reply::Json).ok_or((405, "모르는 일".into()))
            }
            // 바깥 프로그램 목록 · 켜고 끄기 (화면에서만)
            (m, p) if p.starts_with("/api/ext/") => crate::ext::api(m, &p["/api/ext/".len()..], &r.body).map(Reply::Json).ok_or((405, "모르는 일".into())),
            _ => Err((405, "모르는 일".into())),
        }
    }
}
/// 화면 창 제목의 앞부분 (v9/시안틀.html 의 title)
const TITLE: &str = "Portfolio Agent Service";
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
    fs::read_dir(exp).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().map(|n| pas_core::docname::is_doc(&n.to_string_lossy())).unwrap_or(false)).filter_map(|p| ms_of(&p)).max().unwrap_or(0)
}
/// 업데이트 바로 앞의 자동 저장(10분 안)이 바탕으로 삼은 문서
pub fn resume_plan(exp: &Path, work: &Path) -> Option<PathBuf> {
    let (t, p) = fs::read_dir(exp.join("자동저장")).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "json").unwrap_or(false)).filter_map(|p| ms_of(&p).map(|t| (t, p))).max()?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
    if now.saturating_sub(t) > 600_000 { return None; }
    let v: Value = serde_json::from_str(fs::read_to_string(p).ok()?.trim_start_matches('\u{feff}')).ok()?;
    // 자동 저장 파일의 때는 폴더에서 가장 새것이 되게 앞당겨 적기도 함(autoinfo::newest) → 「10분 안」은 문서에 적힌 때로 다시 봄
    let made = v["고친때"].as_str().and_then(|s| chrono::NaiveDateTime::parse_from_str(s, "%Y%m%d-%H%M%S").ok()).and_then(|d| d.and_local_timezone(chrono::Local).latest()).map(|d| d.timestamp_millis());
    if made.map(|m| (now as i64 - m).abs() > 600_000).unwrap_or(t > now + 600_000) { return None; }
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
    let tag = format!("<script nonce=\"{n}\">window.__pasToken={};window.__pasDir={};window.__pasResume={};</script><script nonce=\"{n}\">{}</script><script nonce=\"{n}\">{}</script>", Value::from(token), Value::from(dir), resume, crate::uiset::page_js(crate::natdir::file(crate::natdir::SET).as_deref(), &ui_file()), upd::PAGE_JS);
    let tag = format!("{tag}<script nonce=\"{n}\">{}</script>", include_str!("report_page.js"));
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
    s.write_all(format!("GET /api/ping HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-PAS-Start: 1\r\nConnection: close\r\n\r\n", p).as_bytes()).ok()?;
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
        // 기본 브라우저를 모르면 Edge나 Chrome을 찾아 켬. 그것도 없으면 윈도우에 맡김
        if let Some((exe, _)) = crate::export::find_browser("auto") { if std::process::Command::new(exe).arg(format!("--app={}", url)).spawn().is_ok() { return; } }
        println!("  Edge나 Chrome을 찾지 못했습니다. 화면이 뜨지 않으면 브라우저를 켜고 이 주소를 붙여 넣어 주세요: {}", url);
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

pub(crate) fn pas_home() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(|| PathBuf::from(".")).join("PAS")
}
/// v2.6.13 기억 파일: 05\_System\설정.json 이 있으면 거기(폴더째 다른 PC로 옮겨도 따라감), 없으면 이 PC의 AppData\PAS\경로.json
fn mem_file() -> PathBuf { crate::sysdir::of_exe().map(|s| s.join("설정.json")).unwrap_or_else(|| pas_home().join("경로.json")) }
fn ui_file() -> PathBuf { mem_file().with_file_name(crate::uiset::FILE) }
/// v2.6.28 화면 설정은 내 문서\Nators-app\FolioCraft\설정.json 에. 그 자리를 쓸 수 없으면 옛 파일에
fn ui_store(b: &[u8]) -> Result<(), String> { match crate::natdir::file(crate::natdir::SET) { Some(p) => crate::uiset::store_near(&p, &ui_file(), b), None => crate::uiset::store(&ui_file(), b) } }
/// 스킨 그림은 화면 설정이 있는 폴더의 「스킨그림」 에 (자리를 옮기면 함께 감)
fn skin_home() -> PathBuf { crate::natdir::file(crate::natdir::SET).unwrap_or_else(ui_file) }
pub fn remembered_root() -> Option<PathBuf> {
    let t = fs::read_to_string(mem_file()).or_else(|_| fs::read_to_string(pas_home().join("경로.json"))).ok()?;
    let v: Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()?;
    v["포트폴리오"].as_str().map(PathBuf::from)
}
const SAVED: &str = "저장폴더";
/// 「폴더 바꾸기」로 골라 둔 문서 폴더 (그 포트폴리오 폴더의 것이고 지금 있을 때만 — 뽑아 둔 USB면 원래 폴더)
fn saved_exp(root: &Path) -> Option<PathBuf> {
    let t = fs::read_to_string(mem_file()).ok()?;
    let v: Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()?;
    let s = &v[SAVED]; if Path::new(s["포트폴리오"].as_str()?) != root { return None; }
    s["길"].as_str().map(PathBuf::from).filter(|p| p.is_dir())
}
/// 골라 둔 문서 폴더 (AI 연결이 쓸 수 있는 자리에 더함)
pub fn saved_dir() -> Option<PathBuf> { saved_exp(&remembered_root()?) }
fn remember_root(p: &Path) { let s = p.to_string_lossy().to_string(); remember_with(|v| v["포트폴리오"] = json!(s)); }
fn remember_with(set: impl FnOnce(&mut Value)) {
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
    let old = v.clone(); set(&mut v); if v == old { return; }
    if let Some(d) = f.parent() { let _ = fs::create_dir_all(d); }
    let _ = inst::write_atomic(&f, serde_json::to_string_pretty(&v).unwrap_or_default().as_bytes());
}

/// 시안 만들기. 문서가 이상해 만들다 멈춰도 프로그램은 살아 있고 까닭을 돌려줌
fn build_safe(d: &Root, plan: &Path) -> Result<String, String> {
    let m = std::panic::catch_unwind(|| crate::sian_build::compose(&d.src, &d.work, &d.out, &plan.to_string_lossy(), "", None, true))
        .unwrap_or_else(|_| Err("문서 속 값이 예상과 달라 읽지 못했습니다".into()))?;
    let html = m.screen()?;
    write_later(m);
    Ok(html)
}
/// 혼자 열리는 시안 HTML · 편집기 JSON 은 화면을 먼저 띄운 뒤 뒤에서 씀 (그 사이 문서를 바꿔 열면 마지막 것만)
fn write_later(m: crate::sian_build::Made) {
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    static LAST: AtomicUsize = AtomicUsize::new(0);
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let n = LAST.fetch_add(1, SeqCst) + 1;
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(4));
        let _g = ONE.lock().unwrap_or_else(|e| e.into_inner());
        if LAST.load(SeqCst) != n { return; }
        m.make_pics();
        if LAST.load(SeqCst) != n { return; }
        if let Err(e) = m.write() { println!("  시안 HTML 파일을 쓰지 못했습니다: {} — {}", m.out.html.display(), e); }
    });
}
/// 켤 때의 화면: 고른 문서 → 최근 문서 차례로 → 지난번 화면 → 까닭만 적은 화면. 돌려줌 = (화면, 알릴 말, 지난번 화면인가)
fn first_page(r: &Root, want: Option<PathBuf>, ver: &str) -> Result<(String, String, bool), String> {
    let mut plans: Vec<PathBuf> = want.into_iter().collect();
    for p in crate::sian_build::plans(&r.work, &r.docs_in()) { if !plans.contains(&p) { plans.push(p); } }
    if plans.is_empty() { println!("[{}] 문서가 없어 첫 화면을 띄웁니다 (새 문서 만들기 · 문서 열기)", ver); return Ok((crate::firstpage::html(), String::new(), false)); }
    let name = |p: &Path| p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let mut bad: Vec<String> = vec![];
    for plan in plans.iter().take(6) {
        println!("[{}] 문서로 화면을 만듭니다: {} (잠시 걸립니다)", ver, name(plan));
        match build_safe(r, plan) {
            Ok(html) => {
                let clock = crate::sian_build::ahead(plan).map(|t| format!("이 PC의 시계가 맞는지 확인해 주세요. 「{}」은 지금보다 뒤인 {}에 저장한 것으로 적혀 있습니다. 시계가 틀리면 방금 저장한 문서 대신 옛 문서가 열릴 수 있습니다.", name(plan), t)).unwrap_or_default();
                let note = if bad.is_empty() { clock } else { format!("열지 못한 문서가 있어 「{}」을 열었습니다.\n{}", name(plan), bad.join("\n")) };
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

/// 프로그램을 그냥 켰을 때는 시작 화면부터 (문서를 눌러 켰거나 업데이트로 이어받을 때는 바로 문서)
fn at_home(url: &str, yes: bool) -> String { if yes { format!("{}#home", url) } else { url.to_string() } }

/// 실행 파일 하나로: 폴더 찾기 → 시안 만들기 → 뒤쪽 처리 켜기 → 화면 띄우기 (창을 닫을 때까지 돎)
pub fn run(given: Option<PathBuf>, sian: Option<PathBuf>, ver: &str) -> Result<(), String> { run_at(given, sian, ver, None) }
/// take = 업데이터가 넘겨준 자리(옛 버전이 쓰던 포트) — 그 자리가 비기를 기다려 같은 자리에 켜고 화면은 새로 띄우지 않음(화면이 스스로 다시 불러옴)
pub fn run_at(given: Option<PathBuf>, sian: Option<PathBuf>, ver: &str, take: Option<u16>) -> Result<(), String> { run_with(given, sian, ver, take, None) }
/// want = 탐색기에서 누른 파일 (PAS 문서 · HTML)
pub fn run_with(given: Option<PathBuf>, sian: Option<PathBuf>, ver: &str, take: Option<u16>, want: Option<PathBuf>) -> Result<(), String> {
    let full = format!("{} #{}", ver, crate::sian_build::build_mark());
    let ver = full.as_str();
    if take.is_some() { println!("[{}] 업데이터가 이 판으로 바꿨습니다 — 같은 화면 자리에 다시 켭니다", ver); }
    // 쓰던 폴더가 먼저: 남에게 받은 폴더 속 문서를 눌러도 그 폴더의 설정으로 켜지지 않게 (문서만 가져옴)
    let r = match (&given, &want) { (None, Some(w)) => Root::mine(remembered_root()).or_else(|| Root::above(w)), _ => Root::find(given.clone(), remembered_root()) }.ok_or_else(|| match given {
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
                if let Some(w) = &want {
                    // 켜진 화면에 넘김. 화면이 떠 있으면 앞으로 꺼내고, 없으면 새 화면이 받아 엶
                    if crate::shellopen::send(&home, &fp, *p, w)? { println!("[{}] 켜진 화면에서 엽니다: {}", ver, w.display()); if crate::winsys::bring_front(TITLE) || !cfg!(windows) { return Ok(()); } }
                }
                println!("[{}] 이미 켜져 있어 화면만 다시 띄웁니다: {}", ver, url);
                open_browser(&at_home(&url, want.is_none()));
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
    { let p = crate::natdir::place(); match (&p.at, &p.want) { (Some(d), _) => println!("[{}] 설정과 기억의 자리: {}", ver, d.display()), (None, w) => println!("[{}] 설정과 기억은 전처럼 {} 에 둡니다. {} {}", ver, home.display(), w.as_ref().map(|w| w.display().to_string()).unwrap_or_default(), p.why) } }
    inst::moved(&home, &fp, &r.root, remembered_root());
    remember_root(&r.root);
    crate::openmark::touch(&r.exp); // 이제 문서를 골라 화면을 만듦 — 그 사이 AI가 바로 저장하지 않게
    println!("[{}] 포트폴리오 폴더: {}", ver, r.root.display());
    let mut notice = String::new();
    // 누른 문서: PAS 문서는 폴더로 가져와 그것으로 켜고, HTML은 화면이 뜬 뒤 칸으로 바꿔 엶
    let mut first: Option<PathBuf> = None;
    let mut want_note = String::new();
    if let Some(w) = &want {
        let got = if crate::shellopen::is_html(w) { crate::shellopen::push(w) } else { crate::shellopen::bring(&r.exp, w).map(|(n, l)| { first = Some(r.exp.join(n)); want_note = l.join("\n"); }) };
        if let Err(e) = got { want_note = format!("{}\n가장 최근 문서를 열었습니다.", e); }
    }
    let mut old = String::new(); // 지난번 화면을 띄웠을 때: 화면이 알리고, 처음 저장할 때 한 번 물음
    let html = match sian {
        Some(h) => fs::read_to_string(&h).map_err(|e| format!("{}: {}", h.display(), e))?,
        None => {
            // v2.6.18 업데이트로 이어받을 때는 하던 작업이 딛고 있던 그 문서로 만들어, 화면이 자동 저장을 그대로 얹을 수 있게
            let (html, n, last) = first_page(&r, take.and_then(|_| resume_plan(&r.exp, &r.work)).or(first), ver)?;
            if last { old = n } else { notice = n }
            if !want_note.is_empty() { notice = if notice.is_empty() { want_note } else { format!("{}\n{}", want_note, notice) }; }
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
    let srv = Server { port, token: tok.clone(), at: std::sync::RwLock::new(r.exp.clone()), olds: std::sync::Mutex::new(Some(r.root.join(EXP)).filter(|d| *d != r.exp).into_iter().collect()), html: std::sync::Mutex::new(with_notice(inject(&html, &tok, &dir, &json!({"take": take.is_some(), "docT": newest_t(&r.exp), "old": old})), &notice).into_bytes()), ver: ver.to_string(), root: r.root.clone(), dirs: Root { root: r.root.clone(), src: r.src.clone(), work: r.work.clone(), exp: r.exp.clone(), out: r.out.clone() }, upd: std::sync::Mutex::new(None), swap: upd::State::default(), fp: fp.clone(), here: Here::default(), hub: Default::default() };
    crate::shellopen::announce(&home, &fp, port); crate::winlink::on_start(ver); crate::tmpclean::start(Some(r.exp.clone()));
    srv.hub.announce(port, ver, &r.root); srv.hub.tick(r.exp.clone()); crate::chat::use_hub(srv.hub.clone(), r.root.clone());
    let url = format!("http://127.0.0.1:{}/", port);
    println!("[{}] 화면: {}", ver, url);
    println!("  저장 · 열기 · AI 제안 받기는 이 창이 맡습니다 (폴더: {}).", r.exp.display());
    println!("  PAS 화면을 닫으면 이 검은 창도 저절로 꺼집니다. 쓰는 동안에는 이 창을 닫지 마세요.");
    println!("  새 버전이 「05_프로그램 제작(GUI_EXE)\\_Update」에 들어오면 화면 왼쪽 아래에 알림이 뜹니다 — 끄지 않고 바꿀 수 있습니다.");
    if take.is_none() || port != take.unwrap_or(0) { open_browser(&at_home(&url, take.is_none() && want.is_none())); }
    serve_upd(l, srv, take.is_some());
    Ok(())
}
/// 지금 켜진 버전 (업데이트 찾기가 같이 씀 — 안 켜진 파일 표시도 여기 남음)
fn me() -> Option<&'static upd::Me> { static ME: std::sync::OnceLock<Option<upd::Me>> = std::sync::OnceLock::new(); ME.get_or_init(upd::Me::now).as_ref() }
/// 뒤쪽 처리 + 새 버전 지켜보기 (15초마다)
fn serve_upd(l: TcpListener, srv: Server, taken: bool) {
    let srv = Arc::new(srv);
    let h = srv.clone();
    std::thread::spawn(move || {
        let t0 = std::time::Instant::now();
        let mut last = t0;
        loop {
            std::thread::sleep(Duration::from_millis(500));
            // 0.5초 쉬었는데 훨씬 지났으면 절전에서 깨어난 것: 브라우저가 끊은 줄을 다시 이을 틈을 줌
            if last.elapsed() > Duration::from_secs(5) { h.here.wait_more(); }
            last = std::time::Instant::now();
            // 새 버전으로 이어받았는데 화면이 그 사이 닫혔으면 2분 뒤 끔
            let orphan = taken && !h.here.seen.load(std::sync::atomic::Ordering::SeqCst) && t0.elapsed() > Duration::from_secs(120);
            if h.here.over(GRACE) || orphan { println!("[{}] PAS 화면이 닫혀 본체도 끕니다.", h.ver); crate::openmark::clear(&h.exp()); h.hub.retire(); crate::ext::quit(); std::process::exit(0); }
        }
    });
    let w = srv.clone();
    std::thread::spawn(move || {
        let me2 = me();
        loop {
            upd::prune(&w.root);
            let c = me2.and_then(|m| upd::find(&w.root, m));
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
        if upd::watch(sw, me(), |id| ping(srv.port).map(|j| j["boot"].as_u64() == Some(id as u64)).unwrap_or(false)) {
            println!("[{}] 새 버전이 켜졌습니다. 이 창은 닫힙니다.", srv.ver);
            crate::ext::quit(); std::process::exit(0);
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
