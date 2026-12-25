//! 브라우저(Edge · Chrome)를 화면 없이 띄워 개발자 도구 통로(DevTools 프로토콜, 웹소켓)로 직접 다룬다.
//! 장점: 인쇄 모드가 「다 그렸음」(window.__printReady)이 될 때까지 기다렸다가 PDF를 뽑고, 같은 창으로 쪽마다 화면을 찍는다.
//! 웹소켓은 손으로 짠 아주 작은 것(127.0.0.1만, 암호 없음).
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex};
use std::time::{Duration, Instant};

/// v2.6.20 하는 일 하나의 손잡이: 다른 줄기에서 취소하고 어디까지 했는지 물음.
/// 취소하면 이 일이 띄운 브라우저와의 통로를 끊음 → 하던 부름이 바로 실패 → Cdp가 버려지며 자기가 띄운 브라우저만 끔
#[derive(Default)]
pub struct Ctl { stop: AtomicBool, sock: Mutex<Option<TcpStream>>, now: Mutex<String>, pub on: Option<Box<dyn Fn(&str, usize, usize) + Send + Sync>> }
pub const STOPPED: &str = "취소했습니다";
impl Ctl {
    pub fn cancel(&self) { self.stop.store(true, Ordering::SeqCst); if let Ok(g) = self.sock.lock() { if let Some(s) = g.as_ref() { let _ = s.shutdown(std::net::Shutdown::Both); } } }
    pub fn stopped(&self) -> bool { self.stop.load(Ordering::SeqCst) }
    pub fn now(&self) -> String { self.now.lock().map(|s| s.clone()).unwrap_or_default() }
}
thread_local! { static CTL: std::cell::RefCell<Option<Arc<Ctl>>> = const { std::cell::RefCell::new(None) }; }
/// 이 줄기에서 f를 하는 동안 손잡이를 걸어 둠
pub fn with_ctl<R>(c: Arc<Ctl>, f: impl FnOnce() -> R) -> R {
    struct Off;
    impl Drop for Off { fn drop(&mut self) { CTL.with(|x| *x.borrow_mut() = None); } }
    CTL.with(|x| *x.borrow_mut() = Some(c));
    let _off = Off;
    f()
}
pub fn ctl() -> Option<Arc<Ctl>> { CTL.with(|x| x.borrow().clone()) }
pub fn stopped() -> bool { ctl().map(|c| c.stopped()).unwrap_or(false) }
/// 어디까지 했는지 (말 · 몇 번째 · 모두) — 취소됐으면 멈춤
pub fn step(say: &str, i: usize, n: usize) -> Result<(), String> {
    let Some(c) = ctl() else { return Ok(()) };
    if c.stopped() { return Err(STOPPED.into()); }
    if let Ok(mut g) = c.now.lock() { *g = say.to_string(); }
    if let Some(f) = &c.on { f(say, i, n); }
    Ok(())
}

pub struct Cdp { child: Child, ws: Option<TcpStream>, next: u64, session: String, prof: PathBuf }

impl Drop for Cdp {
    fn drop(&mut self) {
        let _ = self.send_raw(&json!({"id": 999_999, "method": "Browser.close"}));
        std::thread::sleep(Duration::from_millis(200));
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.prof);
    }
}

fn ws_send(s: &mut TcpStream, data: &[u8], opcode: u8) -> std::io::Result<()> {
    let mut h = vec![0x80 | opcode];
    let n = data.len();
    if n < 126 { h.push(0x80 | n as u8); } else if n < 65536 { h.push(0x80 | 126); h.extend_from_slice(&(n as u16).to_be_bytes()); } else { h.push(0x80 | 127); h.extend_from_slice(&(n as u64).to_be_bytes()); }
    let key = [0x12u8, 0x34, 0x56, 0x78];
    h.extend_from_slice(&key);
    let mut body = data.to_vec();
    for (i, b) in body.iter_mut().enumerate() { *b ^= key[i % 4]; }
    s.write_all(&h)?;
    s.write_all(&body)?;
    s.flush()
}
fn ws_recv(s: &mut TcpStream) -> std::io::Result<Vec<u8>> {
    let mut msg = vec![];
    loop {
        let mut h = [0u8; 2];
        s.read_exact(&mut h)?;
        let (fin, op) = (h[0] & 0x80 != 0, h[0] & 0x0f);
        let mut n = (h[1] & 0x7f) as u64;
        if n == 126 { let mut b = [0u8; 2]; s.read_exact(&mut b)?; n = u16::from_be_bytes(b) as u64; } else if n == 127 { let mut b = [0u8; 8]; s.read_exact(&mut b)?; n = u64::from_be_bytes(b); }
        let mask = if h[1] & 0x80 != 0 { let mut m = [0u8; 4]; s.read_exact(&mut m)?; Some(m) } else { None };
        let mut data = vec![0u8; n as usize];
        s.read_exact(&mut data)?;
        if let Some(m) = mask { for (i, b) in data.iter_mut().enumerate() { *b ^= m[i % 4]; } }
        match op {
            0x9 => { ws_send(s, &data, 0xA)?; continue; }
            0xA => continue,
            0x8 => return Err(std::io::Error::new(std::io::ErrorKind::ConnectionAborted, "닫힘")),
            _ => {}
        }
        msg.extend_from_slice(&data);
        if fin { return Ok(msg); }
    }
}

impl Cdp {
    /// 브라우저를 띄우고 빈 쪽 하나에 붙음
    pub fn launch(browser: &Path) -> Result<Cdp, String> {
        let prof = std::env::temp_dir().join(format!("pas_cdp_{}_{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
        let _ = std::fs::create_dir_all(&prof);
        let mut args: Vec<String> = vec!["--headless".into(), "--disable-gpu".into(), "--no-first-run".into(), "--no-default-browser-check".into(), "--disable-extensions".into(),
            "--hide-scrollbars".into(), "--mute-audio".into(), "--remote-debugging-port=0".into(), "--remote-allow-origins=*".into(), format!("--user-data-dir={}", prof.display()), "about:blank".into()];
        if !cfg!(windows) { args.insert(0, "--no-sandbox".into()); }
        let child = crate::export::hidden(Command::new(browser).args(&args).stdout(Stdio::null()).stderr(Stdio::piped())).spawn().map_err(|e| format!("{}: 실행하지 못했습니다 ({})", browser.display(), e))?;
        let mut me = Cdp { child, ws: None, next: 1, session: String::new(), prof: prof.clone() };
        // DevToolsActivePort 파일(1줄 포트, 2줄 길)을 기다림
        let t0 = Instant::now();
        let (port, path) = loop {
            if let Ok(t) = std::fs::read_to_string(prof.join("DevToolsActivePort")) {
                let mut l = t.lines();
                if let (Some(p), Some(w)) = (l.next(), l.next()) { break (p.trim().to_string(), w.trim().to_string()); }
            }
            if let Ok(Some(_)) = me.child.try_wait() { return Err("브라우저가 바로 끝났습니다".into()); }
            if stopped() { return Err(STOPPED.into()); }
            if t0.elapsed() > Duration::from_secs(30) { return Err("브라우저 개발자 도구 통로가 열리지 않았습니다".into()); }
            std::thread::sleep(Duration::from_millis(100));
        };
        if let Some(e) = me.child.stderr.take() { std::thread::spawn(move || { for _ in BufReader::new(e).lines() {} }); }
        let mut s = TcpStream::connect(format!("127.0.0.1:{}", port)).map_err(|e| format!("브라우저에 붙지 못함: {}", e))?;
        write!(s, "GET {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: cGFzLXBvcnRmb2xpby0xMjM0\r\nSec-WebSocket-Version: 13\r\n\r\n", path, port).map_err(|e| e.to_string())?;
        let mut head = vec![];
        let mut b = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") { s.read_exact(&mut b).map_err(|e| format!("웹소켓 인사 실패: {}", e))?; head.push(b[0]); if head.len() > 8192 { return Err("웹소켓 인사가 이상함".into()); } }
        if !String::from_utf8_lossy(&head).contains(" 101 ") { return Err(format!("웹소켓 인사 거절: {}", String::from_utf8_lossy(&head).lines().next().unwrap_or(""))); }
        s.set_read_timeout(Some(Duration::from_secs(120))).ok();
        if let Some(c) = ctl() { if let Ok(mut g) = c.sock.lock() { *g = s.try_clone().ok(); } if c.stopped() { return Err(STOPPED.into()); } }
        me.ws = Some(s);
        let t = me.call("Target.createTarget", json!({"url": "about:blank"}), false)?;
        let tid = t["targetId"].as_str().ok_or("쪽을 만들지 못함")?.to_string();
        let a = me.call("Target.attachToTarget", json!({"targetId": tid, "flatten": true}), false)?;
        me.session = a["sessionId"].as_str().ok_or("쪽에 붙지 못함")?.to_string();
        me.call("Page.enable", json!({}), true)?;
        me.call("Runtime.enable", json!({}), true)?;
        Ok(me)
    }
    fn send_raw(&mut self, v: &Value) -> std::io::Result<()> { match self.ws.as_mut() { Some(w) => ws_send(w, v.to_string().as_bytes(), 0x1), None => Err(std::io::Error::new(std::io::ErrorKind::NotConnected, "안 붙음")) } }
    /// 명령 하나 보내고 답을 기다림 (그 사이 오는 알림은 버림)
    pub fn call(&mut self, method: &str, params: Value, in_page: bool) -> Result<Value, String> {
        let id = self.next; self.next += 1;
        let mut m = json!({"id": id, "method": method, "params": params});
        if in_page { m["sessionId"] = json!(self.session); }
        self.send_raw(&m).map_err(|e| if stopped() { STOPPED.to_string() } else { format!("{}: 보내지 못함 ({})", method, e) })?;
        loop {
            let r = ws_recv(self.ws.as_mut().ok_or("안 붙음")?).map_err(|e| if stopped() { STOPPED.to_string() } else { format!("{}: 답을 받지 못함 ({})", method, e) })?;
            let v: Value = serde_json::from_slice(&r).unwrap_or(Value::Null);
            if v["id"].as_u64() == Some(id) {
                if !v["error"].is_null() { return Err(format!("{}: {}", method, v["error"]["message"].as_str().unwrap_or("오류"))); }
                return Ok(v["result"].clone());
            }
        }
    }
    pub fn eval(&mut self, js: &str) -> Value { self.call("Runtime.evaluate", json!({"expression": js, "returnByValue": true}), true).map(|r| r["result"]["value"].clone()).unwrap_or(Value::Null) }
    /// 기다려야 하는 것(Promise)의 답
    pub fn eval_wait(&mut self, js: &str) -> Result<Value, String> {
        let r = self.call("Runtime.evaluate", json!({"expression": js, "returnByValue": true, "awaitPromise": true}), true)?;
        if !r["exceptionDetails"].is_null() { return Err(r["exceptionDetails"]["exception"]["description"].as_str().or(r["exceptionDetails"]["text"].as_str()).unwrap_or("화면에서 멈춤").to_string()); }
        Ok(r["result"]["value"].clone())
    }
    /// 주소 열고 인쇄 모드가 준비될 때까지 (최대 wait). 돌려줌: 인쇄 모드 준비됨?
    pub fn open(&mut self, url: &str, wait: Duration) -> Result<bool, String> {
        self.call("Page.navigate", json!({"url": "about:blank"}), true)?;
        self.call("Page.navigate", json!({"url": url}), true)?;
        let t0 = Instant::now();
        let mut loaded_at: Option<Instant> = None;
        loop {
            if stopped() { return Err(STOPPED.into()); }
            let st = self.eval("JSON.stringify([document.readyState, window.__printReady === true, Array.from(document.images).every(i => i.complete || i.loading === 'lazy' && !i.getClientRects().length), document.title, location.href.slice(0, 40), document.images.length, window.__printError || null])");
            // 숨은 페이지의 그림(loading=lazy)은 끝내 들어오지 않으므로 세지 않음 — 세면 한 페이지만 찍을 때 늘 끝까지(30초) 기다림
            let st: Value = serde_json::from_str(st.as_str().unwrap_or("[]")).unwrap_or(json!([]));
            if let Some(e) = st[6].as_str() { return Err(e.to_string()); } // 없는 페이지 · 묶음 (v2.6.20)
            let (complete, ready, imgs) = (st[0] == "complete", st[1] == true || st[3].as_str().map(|t| t.contains("[준비됨]")).unwrap_or(false), st[2] == true);
            if complete && ready && imgs { std::thread::sleep(Duration::from_millis(300)); return Ok(true); }
            if complete && loaded_at.is_none() { loaded_at = Some(Instant::now()); }
            // 인쇄 모드가 없는 시안: 다 읽고 그림까지 들어오면 4초 더 보고 그대로
            if let Some(t) = loaded_at { if imgs && t.elapsed() > Duration::from_secs(4) { return Ok(false); } }
            if t0.elapsed() > wait { return Ok(ready); }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    /// 인쇄 모드가 없는 시안(v2.6.2 화면)용: 탭에 숨은 쪽을 모두 보이게 하고, page:n 이면 그 쪽만
    pub fn show_sheets(&mut self, range: &str) {
        let only = range.strip_prefix("page:").and_then(|n| n.parse::<usize>().ok()).map(|n| n.saturating_sub(1) as i64).unwrap_or(-1);
        self.eval(&format!("(() => {{ document.querySelectorAll('.tabhide').forEach(e => e.classList.remove('tabhide')); document.body.setAttribute('data-tab', 'all'); const only = {}; if (only >= 0) document.querySelectorAll('.pwrap').forEach(w => {{ if (w.id !== 'pg' + only) w.style.display = 'none'; }}); return true; }})()", only));
        std::thread::sleep(Duration::from_millis(300));
    }
    pub fn pdf(&mut self, w_mm: f64, h_mm: f64) -> Result<Vec<u8>, String> {
        let mut o = json!({"printBackground": true, "preferCSSPageSize": true, "displayHeaderFooter": false,
            "paperWidth": w_mm / 25.4, "paperHeight": h_mm / 25.4, "marginTop": 0, "marginBottom": 0, "marginLeft": 0, "marginRight": 0, "generateTaggedPDF": true, "generateDocumentOutline": true});
        // v2.6.27 책갈피(12-11). 이 두 가지를 모르는 옛 브라우저면 빼고 다시
        let r = match self.call("Page.printToPDF", o.clone(), true) {
            Err(e) if e != STOPPED && !stopped() => { eprintln!("책갈피 없이 다시 뽑음: {}", e); if let Some(m) = o.as_object_mut() { m.remove("generateTaggedPDF"); m.remove("generateDocumentOutline"); } self.call("Page.printToPDF", o, true)? }
            r => r?,
        };
        pas_core::b64::decode(r["data"].as_str().ok_or("PDF 자료가 없음")?)
    }
    pub fn shot(&mut self, w: u32, h: u32) -> Result<Vec<u8>, String> {
        self.call("Emulation.setDeviceMetricsOverride", json!({"width": w, "height": h, "deviceScaleFactor": 1, "mobile": false}), true)?;
        let r = self.call("Page.captureScreenshot", json!({"format": "png", "clip": {"x": 0, "y": 0, "width": w, "height": h, "scale": 1}}), true)?;
        pas_core::b64::decode(r["data"].as_str().ok_or("그림 자료가 없음")?)
    }
}
