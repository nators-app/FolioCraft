//! 바깥 프로그램(MCP 서버) 부르기 — stdio · 한 줄 JSON · 비동기 런타임 없음.
//! 셸을 거치지 않음: 실행 파일 절대 길 + 인자 목록. 시간 · 크기 한도, 환경 변수는 정한 것만 넘김.
//! 규칙: 등록해도 꺼짐 → 켜도 도구는 모두 꺼짐 → 작가가 켠 도구만 부름. 설명이 바뀐 도구는 다시 꺼짐.
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct Limits { pub start: Duration, pub call: Duration, pub line: usize, pub text: usize, pub image: usize, pub images: usize, pub tools: usize }
impl Default for Limits { fn default() -> Self { Limits { start: Duration::from_secs(20), call: Duration::from_secs(120), line: 48 << 20, text: 64 << 10, image: 24 << 20, images: 8, tools: 2000 } } }

/// 켜는 데 필요한 것 (store::Item 에서 만듦)
#[derive(Clone, Debug)]
pub struct Entry { pub id: String, pub cmd: PathBuf, pub args: Vec<String>, pub cwd: PathBuf, pub on: bool,
    /// 켠 도구 → 켤 때의 지문(설명 · 입력 모양). 지금 지문과 다르면 꺼진 것으로 봄
    pub allow: BTreeMap<String, String> }

#[derive(Debug, Clone, PartialEq)]
pub enum Fail { Off(String), NotAllowed(String), Changed(String), Start(String), Timeout(Duration), Closed(String), TooBig(usize), Refused(String), Proto(String) }
impl Fail { pub fn say(&self) -> String { match self {
    Fail::Off(n) => format!("「{}」 연결이 꺼져 있습니다", n), Fail::NotAllowed(t) => format!("「{}」 기능은 아직 켜지 않았습니다", t), Fail::Changed(t) => format!("「{}」 기능의 설명이 바뀌어 다시 꺼 두었습니다 — 확인하고 켜 주세요", t),
    Fail::Start(e) => format!("프로그램을 켜지 못했습니다: {}", e), Fail::Timeout(d) => format!("{}초 안에 답이 없어 멈췄습니다", d.as_secs()), Fail::Closed(e) => format!("프로그램이 꺼졌습니다{}", if e.is_empty() { String::new() } else { format!(": {}", e) }),
    Fail::TooBig(n) => format!("답이 너무 커서 버렸습니다 ({}MB 넘음)", n >> 20), Fail::Refused(e) => format!("프로그램이 못 한다고 했습니다: {}", e), Fail::Proto(e) => format!("알아들을 수 없는 답: {}", e) } } }

#[derive(Debug, Clone)]
pub struct Tool { pub name: String, pub desc: String, pub schema: Value, pub mark: String, pub read_only: bool, pub destructive: bool }
/// FNV-1a 64 — 바뀌었는지 보는 지문 (비밀 지키기용 아님)
fn mark(v: &Value) -> String { let mut h = 0xcbf29ce484222325u64; for b in v.to_string().bytes() { h = (h ^ b as u64).wrapping_mul(0x100000001b3); } format!("{:016x}", h) }
#[derive(Debug, Default)]
pub struct Reply { pub text: String, pub cut: bool, pub images: Vec<(String, String)>, pub data: Value, pub dropped: usize, pub ms: u128 }

type Wait = Arc<Mutex<HashMap<u64, mpsc::Sender<Result<Value, Fail>>>>>;
pub struct Conn { child: Child, sin: Pen, wait: Wait, next: u64, err: Arc<Mutex<String>>, dead: Arc<Mutex<Option<Fail>>>, pub lim: Limits, pub tools: Vec<Tool>, pub server: Value, entry: Entry, pub used: Instant, _job: Option<super::job::Job> }

/// 자식에게 넘길 환경 변수: 이것만. (열쇠가 든 변수가 바깥 프로그램으로 새지 않게)
const ENV: [&str; 22] = ["PATH", "PATHEXT", "SYSTEMROOT", "WINDIR", "SYSTEMDRIVE", "COMSPEC", "TEMP", "TMP", "USERPROFILE", "USERNAME", "HOMEDRIVE", "HOMEPATH", "APPDATA", "LOCALAPPDATA", "PROGRAMDATA", "PROGRAMFILES", "PROGRAMFILES(X86)", "NUMBER_OF_PROCESSORS", "HOME", "LANG", "TMPDIR", "XDG_RUNTIME_DIR"];

/// 쓰는 일은 따로 스레드에서: 프로그램이 입력을 안 읽어도 우리 쪽 시간 제한이 지켜짐. None = 입력 닫기
type Pen = mpsc::Sender<Option<String>>;
fn send(s: &Pen, v: &Value) -> Result<(), Fail> { s.send(Some(format!("{}\n", v))).map_err(|_| Fail::Closed(String::new())) }
fn pen(mut w: ChildStdin) -> Pen { let (tx, rx) = mpsc::channel::<Option<String>>(); std::thread::spawn(move || { while let Ok(Some(t)) = rx.recv() { if w.write_all(t.as_bytes()).and_then(|_| w.flush()).is_err() { break; } } }); tx }

impl Conn {
    pub fn open(e: &Entry, lim: Limits) -> Result<Conn, Fail> {
        if !e.on { return Err(Fail::Off(e.id.clone())); }
        super::store::exe_ok(&e.cmd).map_err(Fail::Start)?;
        let mut c = Command::new(&e.cmd);
        c.args(&e.args).current_dir(&e.cwd).env_clear().stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        for (k, v) in std::env::vars_os() { if ENV.iter().any(|x| k.to_string_lossy().eq_ignore_ascii_case(x)) { c.env(k, v); } }
        #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
        let mut child = c.spawn().map_err(|e| Fail::Start(e.to_string()))?;
        let job = super::job::Job::hold(&child);
        let (Some(i), Some(out), Some(er)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else { let _ = child.kill(); return Err(Fail::Start("입출력을 잇지 못했습니다".into())) };
        let sin = pen(i);
        let (wait, dead, err): (Wait, Arc<Mutex<Option<Fail>>>, Arc<Mutex<String>>) = Default::default();
        { let err = err.clone(); std::thread::spawn(move || { let mut r = BufReader::new(er); let mut b = vec![]; loop { b.clear(); match (&mut r).take(4096).read_until(b'\n', &mut b) { Ok(0) | Err(_) => break, Ok(_) => if let Ok(mut s) = err.lock() { s.push_str(&String::from_utf8_lossy(&b)); let n = s.len(); if n > 8192 { let mut i = n - 4096; while !s.is_char_boundary(i) { i += 1; } *s = s[i..].to_string(); } } } } }); }
        { let (wait, dead, sin, max) = (wait.clone(), dead.clone(), sin.clone(), lim.line);
          std::thread::spawn(move || {
            let mut r = BufReader::new(out); let mut b = vec![];
            let why = loop {
                b.clear();
                match (&mut r).take(max as u64 + 1).read_until(b'\n', &mut b) { Ok(0) => break Fail::Closed(String::new()), Err(e) => break Fail::Closed(e.to_string()), Ok(_) => {} }
                if b.len() > max { break Fail::TooBig(max); }
                let Ok(v) = serde_json::from_slice::<Value>(&b) else { continue }; // 프로토콜 아닌 줄(로그)은 넘김
                if v.get("method").is_some() {
                    // 서버가 우리에게 부탁(sampling · elicitation · roots …): ping 말고는 모두 거절
                    if let Some(id) = v.get("id") { let a = if v["method"] == "ping" { json!({"jsonrpc": "2.0", "id": id, "result": {}}) } else { json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "not supported"}}) }; let _ = send(&sin, &a); }
                    continue;
                }
                let Some(id) = v["id"].as_u64() else { continue };
                if let Some(t) = wait.lock().ok().and_then(|mut w| w.remove(&id)) { let _ = t.send(if v["error"].is_object() { Err(Fail::Refused(v["error"]["message"].as_str().unwrap_or("").chars().take(500).collect())) } else { Ok(v["result"].clone()) }); }
            };
            if let Ok(mut d) = dead.lock() { *d = Some(why.clone()); }
            if let Ok(mut w) = wait.lock() { for (_, t) in w.drain() { let _ = t.send(Err(why.clone())); } }
          }); }
        let mut me = Conn { child, sin, wait, next: 0, err, dead, lim, tools: vec![], server: Value::Null, entry: e.clone(), used: Instant::now(), _job: job };
        let t = me.lim.start;
        let i = me.ask("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "pas", "title": "PAS", "version": env!("CARGO_PKG_VERSION")}}), t)?;
        if !["2024-11-05", "2025-03-26", "2025-06-18"].contains(&i["protocolVersion"].as_str().unwrap_or("")) { return Err(Fail::Proto("버전이 맞지 않습니다".into())); }
        me.server = i["serverInfo"].clone();
        send(&me.sin, &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        let mut cur = Value::Null;
        for _ in 0..50 {
            let l = me.ask("tools/list", if cur.is_null() { json!({}) } else { json!({"cursor": cur}) }, t)?;
            for x in l["tools"].as_array().ok_or(Fail::Proto("도구 목록이 없음".into()))? {
                if me.tools.len() >= me.lim.tools { break; }
                let Some(n) = x["name"].as_str().filter(|n| n.len() <= 128) else { continue };
                let an = &x["annotations"];
                me.tools.push(Tool { name: n.into(), desc: x["description"].as_str().unwrap_or("").chars().take(2000).collect(), schema: x["inputSchema"].clone(), mark: mark(&json!([x["description"], x["inputSchema"]])), read_only: an["readOnlyHint"] == true, destructive: an["destructiveHint"] == true });
            }
            cur = l["nextCursor"].clone(); if cur.is_null() { break; }
        }
        Ok(me)
    }
    fn ask(&mut self, m: &str, p: Value, t: Duration) -> Result<Value, Fail> {
        if let Some(d) = self.dead.lock().ok().and_then(|d| d.clone()) { return Err(self.with_err(d)); }
        self.next += 1; let id = self.next; let (tx, rx) = mpsc::channel();
        if let Ok(mut w) = self.wait.lock() { w.insert(id, tx); }
        // 넣은 바로 그때 꺼졌으면 아무도 답하지 않으므로 다시 봄
        if self.dead.lock().ok().map(|d| d.is_some()).unwrap_or(true) { self.forget(id); return Err(self.with_err(Fail::Closed(String::new()))); }
        send(&self.sin, &json!({"jsonrpc": "2.0", "id": id, "method": m, "params": p})).map_err(|e| self.with_err(e))?;
        self.used = Instant::now();
        match rx.recv_timeout(t) {
            Ok(r) => r.map_err(|e| self.with_err(e)),
            Err(_) => { self.forget(id); let _ = send(&self.sin, &json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id, "reason": "timeout"}})); Err(Fail::Timeout(t)) }
        }
    }
    fn forget(&self, id: u64) { if let Ok(mut w) = self.wait.lock() { w.remove(&id); } }
    fn with_err(&self, f: Fail) -> Fail { match f { Fail::Closed(e) if e.is_empty() => { std::thread::sleep(Duration::from_millis(50)); Fail::Closed(self.err.lock().map(|s| s.trim().chars().rev().take(300).collect::<String>().chars().rev().collect()).unwrap_or_default()) } f => f } }
    /// 이 도구를 불러도 되는가
    pub fn may(&self, tool: &str) -> Result<(), Fail> {
        let t = self.tools.iter().find(|t| t.name == tool).ok_or(Fail::NotAllowed(tool.into()))?;
        match self.entry.allow.get(tool) { None => Err(Fail::NotAllowed(tool.into())), Some(m) if *m != t.mark => Err(Fail::Changed(tool.into())), _ => Ok(()) }
    }
    /// 목록 파일을 다시 읽은 뒤 켠 도구를 맞춤
    pub fn set_allow(&mut self, a: BTreeMap<String, String>) { self.entry.allow = a; }
    pub fn allow(&mut self, tool: &str) { if let Some(t) = self.tools.iter().find(|t| t.name == tool) { self.entry.allow.insert(tool.into(), t.mark.clone()); } }
    pub fn call(&mut self, tool: &str, args: Value) -> Result<Reply, Fail> {
        self.may(tool)?;
        let t0 = Instant::now();
        let r = self.ask("tools/call", json!({"name": tool, "arguments": args}), self.lim.call)?;
        let mut o = Reply { data: r["structuredContent"].clone(), ms: t0.elapsed().as_millis(), ..Default::default() };
        if o.data.to_string().len() > self.lim.text { o.data = Value::Null; o.cut = true; }
        for c in r["content"].as_array().cloned().unwrap_or_default() {
            match c["type"].as_str() {
                Some("text") => { let s = c["text"].as_str().unwrap_or(""); let room = self.lim.text.saturating_sub(o.text.len()); if s.len() > room { let mut i = room; while !s.is_char_boundary(i) { i -= 1; } o.text += &s[..i]; o.cut = true; } else { o.text += s; o.text.push('\n'); } }
                Some("image") => { let (m, d) = (c["mimeType"].as_str().unwrap_or(""), c["data"].as_str().unwrap_or("")); if ["image/png", "image/jpeg", "image/webp"].contains(&m) && d.len() * 3 / 4 <= self.lim.image && o.images.len() < self.lim.images { o.images.push((m.into(), d.into())); } else { o.dropped += 1; } }
                _ => o.dropped += 1, // 소리 · 링크 · 끼운 자료는 따라가지 않음
            }
        }
        if r["isError"] == true { return Err(Fail::Refused(o.text.trim().chars().take(500).collect())); }
        Ok(o)
    }
    pub fn alive(&mut self) -> bool { matches!(self.child.try_wait(), Ok(None)) }
    pub fn pid(&self) -> u32 { self.child.id() }
}
impl Drop for Conn {
    /// 입력을 닫아 스스로 끝나게 하고, 2초 뒤에도 켜져 있으면 끔
    fn drop(&mut self) {
        let _ = self.sin.send(None);
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(2) { if let Ok(Some(_)) = self.child.try_wait() { return; } std::thread::sleep(Duration::from_millis(20)); }
        let _ = self.child.kill(); let _ = self.child.wait();
    }
}
