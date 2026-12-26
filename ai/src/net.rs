//! 보내기. 갈 수 있는 곳은 제공자 층이 정한 주소뿐이고, 다른 곳으로 넘기기(redirect)는 따라가지 않음 (열쇠가 딴 데로 가지 않게).
use crate::types::Fail;
use std::future::Future;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::pin::{pin, Pin};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
pub struct Cancel(pub Arc<AtomicBool>);
impl Cancel {
    pub fn stop(&self) { self.0.store(true, SeqCst) }
    pub fn on(&self) -> bool { self.0.load(SeqCst) }
    /// 기다리기 (멈춤을 누르면 바로 false)
    pub fn sleep(&self, ms: u64) -> bool { let t = Instant::now(); while t.elapsed() < Duration::from_millis(ms) { if self.on() { return false; } std::thread::sleep(Duration::from_millis(20.min(ms))); } !self.on() }
}
#[derive(Debug, Default)]
pub struct Resp { pub status: u16, pub retry_after: Option<u64>, /** 200이 아닐 때의 글 (64KB까지) */ pub err: Vec<u8> }

pub trait Net: Send + Sync {
    /// 200이면 조각마다 on 을 부름. 조각이 이만큼(idle) 안 오면 끊긴 것으로 봄
    fn post(&self, base: &str, path: &str, headers: &[(&'static str, String)], body: &[u8], idle: Duration, cancel: &Cancel, on: &mut dyn FnMut(&[u8])) -> Result<Resp, Fail>;
}
pub type Fut<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;
/// 부르는 고리(call · agent)가 쓰는 길. 설치판은 Net 을 그대로 감싼 Wait, 웹은 브라우저의 fetch (webai)
pub trait Wire {
    #[allow(clippy::too_many_arguments)]
    fn post<'a>(&'a self, base: &'a str, path: &'a str, headers: &'a [(&'static str, String)], body: &'a [u8], idle: Duration, cancel: &'a Cancel, on: &'a mut dyn FnMut(&[u8])) -> Fut<'a, Result<Resp, Fail>>;
    /// 기다리기 (멈춤을 누르면 바로 false)
    fn sleep<'a>(&'a self, ms: u64, cancel: &'a Cancel) -> Fut<'a, bool>;
    /// 0..n 가운데 하나 (다시 해 보는 때를 흩음)
    fn jitter(&self, n: u64) -> u64;
}
/// 끝날 때까지 막고 기다리는 길 (설치판)
pub struct Wait<'n>(pub &'n dyn Net);
impl Wire for Wait<'_> {
    fn post<'a>(&'a self, base: &'a str, path: &'a str, headers: &'a [(&'static str, String)], body: &'a [u8], idle: Duration, cancel: &'a Cancel, on: &'a mut dyn FnMut(&[u8])) -> Fut<'a, Result<Resp, Fail>> { Box::pin(async move { self.0.post(base, path, headers, body, idle, cancel, on) }) }
    fn sleep<'a>(&'a self, ms: u64, cancel: &'a Cancel) -> Fut<'a, bool> { Box::pin(async move { cancel.sleep(ms) }) }
    fn jitter(&self, n: u64) -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as u64 % n.max(1)).unwrap_or(0) }
}
/// Wait 위에서 도는 일은 멈춰 기다리는 데가 없어 한 번에 끝남
pub fn now<T>(f: impl Future<Output = T>) -> T {
    let mut f = pin!(f);
    loop { if let Poll::Ready(v) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) { return v; } std::thread::yield_now(); }
}
const ERR_MAX: usize = 64 * 1024;
fn net(e: impl ToString) -> Fail { Fail::Net(e.to_string()) }

/// 이 PC 안(127.0.0.1)만 가는 맨 소켓 — Ollama 와 시험용 가짜 서버
pub struct Local;
impl Net for Local {
    fn post(&self, base: &str, path: &str, headers: &[(&'static str, String)], body: &[u8], idle: Duration, cancel: &Cancel, on: &mut dyn FnMut(&[u8])) -> Result<Resp, Fail> { self.go("POST", base, path, headers, body, idle, cancel, on) }
}
impl Local {
    /// 켜져 있는지 · 어떤 모델이 있는지 물을 때 (이 PC 안만)
    pub fn get(&self, base: &str, path: &str, idle: Duration) -> Result<Vec<u8>, Fail> {
        let mut out = vec![];
        let r = self.go("GET", base, path, &[], &[], idle, &Cancel::default(), &mut |b| if out.len() < 4 << 20 { out.extend_from_slice(b) })?;
        if r.status == 200 { Ok(out) } else { Err(Fail::Server(r.status)) }
    }
    #[allow(clippy::too_many_arguments)]
    fn go(&self, verb: &str, base: &str, path: &str, headers: &[(&'static str, String)], body: &[u8], idle: Duration, cancel: &Cancel, on: &mut dyn FnMut(&[u8])) -> Result<Resp, Fail> {
        let host = base.strip_prefix("http://").ok_or(Fail::Bad("이 PC 안 주소가 아님".into()))?;
        let addr = host.to_socket_addrs().map_err(net)?.find(|a| a.ip().is_loopback()).ok_or(Fail::Bad("이 PC 안 주소가 아님".into()))?;
        let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(3)).map_err(net)?;
        s.set_read_timeout(Some(Duration::from_millis(100))).map_err(net)?;
        s.set_write_timeout(Some(Duration::from_secs(30))).map_err(net)?;
        let mut h = format!("{} {} HTTP/1.1\r\nHost: {}\r\nContent-Length: {}\r\nConnection: close\r\n", verb, path, host, body.len());
        for (k, v) in headers { if v.contains(['\r', '\n']) { return Err(Fail::Key); } h += &format!("{}: {}\r\n", k, v); }
        s.write_all((h + "\r\n").as_bytes()).and_then(|_| s.write_all(body)).map_err(net)?;
        let mut r = Rd { s, buf: vec![], idle, cancel };
        let head = loop { if let Some(i) = r.buf.windows(4).position(|w| w == b"\r\n\r\n") { let h = String::from_utf8_lossy(&r.buf[..i]).to_string(); r.buf.drain(..i + 4); break h; } if r.buf.len() > ERR_MAX || !r.more()? { return Err(net("답 머리가 없음")); } };
        let mut ls = head.lines();
        let status: u16 = ls.next().and_then(|l| l.split_whitespace().nth(1)).and_then(|c| c.parse().ok()).ok_or_else(|| net("답 머리"))?;
        let (mut len, mut chunked, mut ra) = (None, false, None);
        for l in ls { if let Some((k, v)) = l.split_once(':') { let v = v.trim(); match k.to_ascii_lowercase().as_str() { "content-length" => len = v.parse::<usize>().ok(), "transfer-encoding" => chunked = v.eq_ignore_ascii_case("chunked"), "retry-after" => ra = v.parse().ok(), _ => {} } } }
        let mut out = Resp { status, retry_after: ra, err: vec![] };
        let mut give = |b: &[u8]| if status == 200 { on(b) } else { let k = ERR_MAX.saturating_sub(out.err.len()).min(b.len()); out.err.extend_from_slice(&b[..k]) };
        if chunked {
            loop {
                let i = loop { if let Some(i) = r.buf.windows(2).position(|w| w == b"\r\n") { break i; } if !r.more()? { return Err(Fail::Broken("조각이 끊김".into())); } };
                let n = usize::from_str_radix(String::from_utf8_lossy(&r.buf[..i]).split(';').next().unwrap_or("").trim(), 16).map_err(|_| Fail::Broken("조각 크기".into()))?;
                r.buf.drain(..i + 2);
                if n == 0 { break; }
                if n > 64 << 20 { return Err(Fail::Broken("조각이 너무 큼".into())); }
                while r.buf.len() < n + 2 { if !r.more()? { return Err(Fail::Broken("조각이 끊김".into())); } }
                give(&r.buf[..n]); r.buf.drain(..n + 2);
            }
        } else {
            let mut got = 0;
            loop {
                if !r.buf.is_empty() { got += r.buf.len(); let b = std::mem::take(&mut r.buf); give(&b); }
                if len.map(|l| got >= l).unwrap_or(false) { break; }
                if !r.more()? { if len.is_some() { return Err(Fail::Broken("답이 끊김".into())); } break; }
            }
        }
        Ok(out)
    }
}
struct Rd<'a> { s: TcpStream, buf: Vec<u8>, idle: Duration, cancel: &'a Cancel }
impl Rd<'_> {
    fn more(&mut self) -> Result<bool, Fail> {
        let t = Instant::now(); let mut b = [0u8; 16384];
        loop {
            if self.cancel.on() { return Err(Fail::Stopped); }
            match self.s.read(&mut b) {
                Ok(0) => return Ok(false), Ok(n) => { self.buf.extend_from_slice(&b[..n]); return Ok(true); }
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => if t.elapsed() > self.idle { return Err(net("답이 오지 않음")); },
                Err(e) => return Err(net(e)),
            }
        }
    }
}

/// 윈도우에 든 HTTPS (WinHTTP). 크레이트 없이 바로 부름: 인증서 · 회사 프록시는 윈도우 설정을 그대로 씀.
#[cfg(windows)]
pub mod win {
    use super::*;
    use std::ffi::c_void;
    use std::sync::atomic::AtomicPtr;
    type H = *mut c_void;
    #[link(name = "winhttp")]
    extern "system" {
        fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> H;
        fn WinHttpConnect(s: H, host: *const u16, port: u16, r: u32) -> H;
        fn WinHttpOpenRequest(c: H, verb: *const u16, path: *const u16, ver: *const u16, refr: *const u16, acc: *const *const u16, flags: u32) -> H;
        fn WinHttpSetTimeouts(h: H, resolve: i32, connect: i32, send: i32, recv: i32) -> i32;
        fn WinHttpSetOption(h: H, opt: u32, buf: *const c_void, len: u32) -> i32;
        fn WinHttpSendRequest(r: H, headers: *const u16, hlen: u32, body: *const c_void, blen: u32, total: u32, ctx: usize) -> i32;
        fn WinHttpReceiveResponse(r: H, x: *mut c_void) -> i32;
        fn WinHttpQueryHeaders(r: H, level: u32, name: *const u16, buf: *mut c_void, len: *mut u32, idx: *mut u32) -> i32;
        fn WinHttpReadData(r: H, buf: *mut c_void, n: u32, got: *mut u32) -> i32;
        fn WinHttpCloseHandle(h: H) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" { fn GetLastError() -> u32; }
    fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    struct Hd(H);
    impl Drop for Hd { fn drop(&mut self) { if !self.0.is_null() { unsafe { WinHttpCloseHandle(self.0); } } } }
    /// 멈춤을 누르면 지켜보던 쪽이 손잡이를 닫아, 막혀 있던 읽기가 바로 풀림
    struct Shared { h: AtomicPtr<c_void>, done: AtomicBool }
    impl Shared { fn close(&self) { let h = self.h.swap(std::ptr::null_mut(), SeqCst); if !h.is_null() { unsafe { WinHttpCloseHandle(h); } } } }
    pub struct WinHttp;
    impl Net for WinHttp {
        fn post(&self, base: &str, path: &str, headers: &[(&'static str, String)], body: &[u8], idle: Duration, cancel: &Cancel, on: &mut dyn FnMut(&[u8])) -> Result<Resp, Fail> {
            let host = base.strip_prefix("https://").filter(|h| !h.contains(['/', ':', '@'])).ok_or(Fail::Bad("https 주소가 아님".into()))?;
            if headers.iter().any(|(_, v)| v.contains(['\r', '\n'])) { return Err(Fail::Key); }
            unsafe {
                let last = |what: &str| if cancel.on() { Fail::Stopped } else { Fail::Net(format!("{} {}", what, GetLastError())) };
                // 4 = 윈도우 프록시 설정을 알아서
                let s = Hd(WinHttpOpen(w("PAS").as_ptr(), 4, std::ptr::null(), std::ptr::null(), 0)); if s.0.is_null() { return Err(last("열기")); }
                WinHttpSetTimeouts(s.0, 10_000, 15_000, 60_000, idle.as_millis().min(i32::MAX as u128) as i32);
                let c = Hd(WinHttpConnect(s.0, w(host).as_ptr(), 443, 0)); if c.0.is_null() { return Err(last("잇기")); }
                // 0x00800000 = WINHTTP_FLAG_SECURE
                let r = WinHttpOpenRequest(c.0, w("POST").as_ptr(), w(path).as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), 0x0080_0000); if r.is_null() { return Err(last("요청")); }
                let sh = Arc::new(Shared { h: AtomicPtr::new(r), done: AtomicBool::new(false) });
                struct End(Arc<Shared>); impl Drop for End { fn drop(&mut self) { self.0.done.store(true, SeqCst); self.0.close(); } }
                let _end = End(sh.clone());
                // 88 = REDIRECT_POLICY, 0 = 따라가지 않음 (꼭 되어야 함) · 63 = DISABLE_FEATURE, 1|4 = 쿠키 · 자동 로그인 끔
                let (never, off) = (0u32, 5u32);
                if WinHttpSetOption(r, 88, &never as *const u32 as *const c_void, 4) == 0 || WinHttpSetOption(r, 63, &off as *const u32 as *const c_void, 4) == 0 { return Err(last("설정")); }
                { let (sh, cc) = (sh.clone(), cancel.clone()); std::thread::spawn(move || while !sh.done.load(SeqCst) { if cc.on() { sh.close(); break; } std::thread::sleep(Duration::from_millis(100)); }); }
                let h = w(&headers.iter().map(|(k, v)| format!("{}: {}\r\n", k, v)).collect::<String>());
                if WinHttpSendRequest(r, h.as_ptr(), (h.len() - 1) as u32, body.as_ptr() as *const c_void, body.len() as u32, body.len() as u32, 0) == 0 { return Err(last("보내기")); }
                if WinHttpReceiveResponse(r, std::ptr::null_mut()) == 0 { return Err(last("받기")); }
                // 0x20000000 = 숫자로 · 19 = 상태 번호 · 36 = Retry-After
                let num = |q: u32| { let (mut v, mut l) = (0u32, 4u32); if WinHttpQueryHeaders(r, q | 0x2000_0000, std::ptr::null(), &mut v as *mut u32 as *mut c_void, &mut l, std::ptr::null_mut()) != 0 { Some(v) } else { None } };
                let mut out = Resp { status: num(19).ok_or_else(|| last("상태"))? as u16, retry_after: num(36).map(|x| x as u64), err: vec![] };
                let mut b = vec![0u8; 16384];
                loop {
                    let mut n = 0u32;
                    if WinHttpReadData(r, b.as_mut_ptr() as *mut c_void, b.len() as u32, &mut n) == 0 { return Err(last("읽기")); }
                    if cancel.on() { return Err(Fail::Stopped); }
                    if n == 0 { break; }
                    let x = &b[..n as usize];
                    if out.status == 200 { on(x) } else { let k = ERR_MAX.saturating_sub(out.err.len()).min(x.len()); out.err.extend_from_slice(&x[..k]); }
                }
                Ok(out)
            }
        }
    }
}
