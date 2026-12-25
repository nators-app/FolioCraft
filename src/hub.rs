//! AI의 눈과 손 — 켜져 있는 PAS(허브)가 화면과 AI를 이어 주는 곳
//!
//!   AI 앱 ─(표준 입출력)→ pas mcp ─(127.0.0.1 · AI용 열쇠)→ 허브 ─(웹소켓 · 화면용 열쇠)→ 화면(WASM)
//!
//! - 화면마다 웹소켓 한 줄 (브라우저의 「한 주소에 6줄」 제한에 걸리지 않고, 가려진 창에서도 바로 받음)
//! - AI가 할 수 있는 일은 아래 `JOBS` 표에 있는 이름뿐. 표에 없는 일 · 허용 단계를 넘는 일은 화면에 보내지도 않음
//! - 「멈추기」는 허브가 기억함: 작가가 다시 맡길 때까지 모든 부탁을 거절 (화면이 끊겨도 멈춤은 남음)
//! - 화면을 움직이거나 고치는 일(손)은 작가가 화면에서 허락한 30분 동안만. 허락은 화면의 진짜 누르기로만 바뀜
//! - 허락이 없을 때 고칠 것은 지금처럼 「제안」 파일로 (mcp.rs apply_commands)
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::{mpsc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

// ───────────────────────── 허용 단계와 할 수 있는 일 ─────────────────────────
/// 끔 = 화면을 못 봄 · 보기 = 보고 말함(고칠 것은 제안 파일로) · 손 = 화면을 직접 움직이고 고침 (작가가 화면에서 허락해야만, 30분)
pub const LEVELS: [&str; 3] = ["끔", "보기", "손"];
const HAND: usize = 2;
pub fn level_no(s: &str) -> usize { LEVELS.iter().position(|x| *x == s).unwrap_or(0) }
/// (일 이름, 필요한 단계, 화면이나 문서를 움직이는가 — 작가가 만지는 동안 양보하는 일)
pub const JOBS: [(&str, usize, bool); 16] = [
    ("화면.보기", 1, false), ("페이지.읽기", 1, false), ("페이지.찍기", 1, false), ("문제.찾기", 1, false), ("글.찾기", 1, false), ("단추.찾기", 1, false), ("문서.꺼내기", 1, false),
    ("말.하기", 1, false), ("말.지우기", 1, false),
    ("페이지.가기", 2, true), ("칸.고르기", 2, true), ("누르기", 2, true), ("끌기", 2, true), ("입력", 2, true), ("명령.바로", 2, true), ("내것.되돌리기", 2, true),
];
pub fn job(n: &str) -> Option<(usize, bool)> { JOBS.iter().find(|j| j.0 == n).map(|j| (j.1, j.2)) }

// ───────────────────────── 열쇠 (운영체제 난수) ─────────────────────────
/// 표준 라이브러리의 해시 씨앗은 운영체제 난수 → 128비트
pub fn secret() -> String {
    use std::hash::{BuildHasher, Hasher};
    (0..2).map(|i| { let mut h = std::collections::hash_map::RandomState::new().build_hasher(); h.write_u32(i); format!("{:016x}", h.finish()) }).collect()
}
/// 한 줄이 멈춰도 다른 줄까지 막히지 않게
fn lk<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
fn same(a: &str, b: &str) -> bool { a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |n, (x, y)| n | (x ^ y)) == 0 }

// ───────────────────────── 이어 주는 파일 ─────────────────────────
/// 허브가 켜질 때 쓰고 AI 쪽(pas mcp)은 읽기만 함.
/// 두 자리에 씀: 스토어판 앱 안에서 켜진 프로그램은 AppData에 쓴 것이 그 앱 전용 자리로 갈 수 있어, 사용자 폴더에도 둠
pub fn link_dirs() -> Vec<PathBuf> {
    let e = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut v = vec![];
    if let Some(h) = e("USERPROFILE").or_else(|| e("HOME")) { v.push(h.join(".pas").join("화면")); }
    if let Some(l) = e("LOCALAPPDATA") { v.push(l.join("PAS").join("화면")); }
    v
}
fn write_private(p: &std::path::Path, t: &str) -> std::io::Result<()> {
    let _ = fs::remove_file(p);
    let mut o = fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    { use std::os::unix::fs::OpenOptionsExt; o.mode(0o600); }
    o.open(p)?.write_all(t.as_bytes())
}
/// AI 쪽: 살아 있는 허브 찾기 (가장 나중에 켜진 것부터). 죽은 파일은 건너뛰기만 함
pub fn find_links() -> Vec<Value> {
    let mut v: Vec<Value> = vec![];
    for d in link_dirs() { for e in fs::read_dir(d).into_iter().flatten().flatten() {
        let Some(j) = fs::read_to_string(e.path()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        if j["port"].as_u64().is_some() && !v.iter().any(|x| x["열쇠"] == j["열쇠"]) { v.push(j); }
    } }
    v.sort_by_key(|j| std::cmp::Reverse(j["켠때"].as_u64().unwrap_or(0)));
    v
}

// ───────────────────────── 상태 ─────────────────────────
struct Win { out: Mutex<TcpStream>, info: Mutex<Value>, touched: Mutex<Instant>, seen: Mutex<Instant> }
#[derive(Clone)]
struct Ctl { level: usize, stopped: bool, hand_until: Option<Instant>, refused: Option<Instant> }
pub struct Hub {
    pub key: String,
    wins: Mutex<BTreeMap<String, std::sync::Arc<Win>>>,
    wait: Mutex<HashMap<u64, (String, mpsc::Sender<Value>)>>,
    next: std::sync::atomic::AtomicU64,
    ctl: Mutex<Ctl>,
    /// 들은 것 (작가의 도장 · 고침 · 고름 · 멈춤 …) 최근 300개
    heard: Mutex<(u64, VecDeque<Value>)>,
    bell: std::sync::Condvar,
    links: Mutex<Vec<PathBuf>>,
    /// AI가 지금 잡고 있는 창 (한 번 잡으면 그 창이 닫힐 때까지)
    held: Mutex<Option<String>>,
    /// 문서 폴더 (AI 쪽이 「화면에 열린 그 문서인가」를 견줌)
    exp: Mutex<PathBuf>,
    /// 내가 쓴 이음 파일의 글 (지워졌으면 다시 씀)
    link: Mutex<String>,
    /// 지켜보는 문서 파일 → 마지막으로 본 (고친 때, 크기) · 화면이 스스로 쓴 것은 여기서 미리 고침
    files: Mutex<HashMap<PathBuf, (u64, u64)>>,
}
const HAND_FOR: Duration = Duration::from_secs(30 * 60);
/// 「안 함」을 누른 뒤 다시 묻지 않는 동안 · 물어보고 기다리는 동안
const REFUSE_FOR: Duration = Duration::from_secs(5 * 60);
const ASK_WAIT: Duration = Duration::from_secs(25);
fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }

impl Default for Hub { fn default() -> Self { Hub { key: secret(), wins: Default::default(), wait: Default::default(), next: Default::default(), ctl: Mutex::new(Ctl { level: 1, stopped: false, hand_until: None, refused: None }), heard: Default::default(), bell: Default::default(), links: Default::default(), held: Default::default(), exp: Default::default(), link: Default::default(), files: Default::default() } } }

impl Hub {
    pub fn announce(&self, port: u16, ver: &str, root: &std::path::Path) {
        *lk(&self.link) = json!({"port": port, "열쇠": self.key, "버전": ver, "pid": std::process::id(), "켠때": now_ms(), "폴더": root}).to_string();
        *lk(&self.links) = link_dirs().into_iter().map(|d| d.join(format!("{}.json", port))).collect();
        self.write_links();
    }
    fn write_links(&self) {
        let t = lk(&self.link).clone();
        for p in lk(&self.links).iter() { if let Some(d) = p.parent() { if fs::create_dir_all(d).is_ok() { let _ = write_private(p, &t); } } }
    }
    /// 이음 파일이 없어졌거나 남의 것으로 바뀐 채 오래가면 다시 씀 (새 버전으로 바꾸다 되돌아온 때)
    fn mend_links(&self) {
        let bad = { let l = lk(&self.links); l.iter().any(|p| p.parent().map(|d| d.is_dir()).unwrap_or(false) && !fs::read_to_string(p).map(|t| t.contains(&self.key)).unwrap_or(false)) };
        if bad { self.write_links(); }
    }
    /// 끌 때 (내가 쓴 것만)
    pub fn retire(&self) { if let Ok(l) = self.links.lock() { for p in l.iter() { if fs::read_to_string(p).map(|t| t.contains(&self.key)).unwrap_or(false) { let _ = fs::remove_file(p); } } } }

    fn level(&self) -> usize {
        let mut c = lk(&self.ctl);
        if c.level == HAND && c.hand_until.map(|t| Instant::now() > t).unwrap_or(true) { c.level = 1; }
        c.level
    }
    fn state(&self) -> Value { let l = self.level(); json!({"꼴": "상태", "허용": LEVELS[l], "멈춤": lk(&self.ctl).stopped, "남은분": lk(&self.ctl).hand_until.filter(|_| l == HAND).map(|t| t.saturating_duration_since(Instant::now()).as_secs().div_ceil(60)), "잡은창": *lk(&self.held)}) }
    fn tell(&self, w: &Win, v: &Value) -> bool { w.out.lock().map(|mut s| ws_write(&mut s, 0x1, v.to_string().as_bytes()).is_ok()).unwrap_or(false) }
    /// 작가가 가장 최근에 만진 화면 하나에만 알림 (떠 있는 화면이 없으면 false)
    pub fn nudge(&self, v: &Value) -> bool {
        let mut ws: Vec<_> = lk(&self.wins).values().cloned().collect();
        ws.sort_by_key(|w| lk(&w.touched).elapsed());
        ws.iter().any(|w| self.tell(w, v))
    }
    fn tell_all(&self, v: &Value) { let ws: Vec<_> = lk(&self.wins).values().cloned().collect(); for w in ws { self.tell(&w, v); } }
    fn hear(&self, win: &str, mut v: Value) {
        let mut h = lk(&self.heard);
        h.0 += 1;
        v["번호"] = json!(h.0); v["창"] = json!(win); v["때"] = json!(chrono::Local::now().format("%H:%M:%S").to_string());
        if let Some(o) = v.as_object_mut() { o.remove("꼴"); }
        // 고르기만 이어지면 마지막 것만 남김
        if v["종류"] == "고름" && h.1.back().map(|b| b["종류"] == "고름").unwrap_or(false) { h.1.pop_back(); }
        h.1.push_back(v);
        while h.1.len() > 300 { h.1.pop_front(); }
        self.bell.notify_all();
    }
    /// 열려 있는 창들 (가장 최근에 작가가 만진 것부터)
    pub fn windows(&self) -> Vec<Value> {
        let held = lk(&self.held).clone();
        let mut v: Vec<(Duration, Value)> = lk(&self.wins).iter().map(|(id, w)| {
            let mut i = lk(&w.info).clone();
            let t = lk(&w.touched).elapsed();
            if let Some(o) = i.as_object_mut() { o.remove("꼴"); }
            i["창"] = json!(id); i["만진지초"] = json!(t.as_secs()); i["잡음"] = json!(held.as_deref() == Some(id));
            (t, i)
        }).collect();
        v.sort_by_key(|x| x.0);
        v.into_iter().map(|x| x.1).collect()
    }
    /// AI에게 보이는 창 목록. 껐거나 멈춘 동안에는 창 이름과 문서 파일 이름만 (열린 문서를 파일로 덮지 않게 하려면 이것은 알아야 함)
    fn seen_windows(&self) -> Vec<Value> {
        let deaf = { let l = self.level(); l == 0 || lk(&self.ctl).stopped };
        self.windows().into_iter().map(|w| if deaf { json!({"창": w["창"], "파일": w["파일"]}) } else { w }).collect()
    }
    /// 부탁이 갈 창: 이름을 줬으면 그 창 → 잡고 있는 창 → 하나뿐이면 그것 → 작가가 가장 최근에 만진 창
    fn pick(&self, want: &str) -> Result<String, String> {
        let l = self.windows();
        let ids: Vec<String> = l.iter().map(|w| w["창"].as_str().unwrap_or("").to_string()).collect();
        if ids.is_empty() { return Err("PAS 화면이 열려 있지 않습니다 (open_screen으로 켜세요)".into()); }
        if !want.is_empty() { return if ids.iter().any(|i| i == want) { Ok(want.into()) } else { Err(format!("「{}」 창은 닫혔습니다. 지금 열린 창: {}", want, ids.join(", "))) }; }
        let mut h = lk(&self.held);
        if let Some(x) = h.as_ref() { if ids.contains(x) { return Ok(x.clone()); } *h = None; }
        *h = ids.first().cloned();
        Ok(ids[0].clone())
    }
    /// 작가가 AI를 멈췄거나 화면을 못 보게 해 두었으면 까닭 (「AI와 대화」가 시작 앞 · 하는 중에 봄)
    pub fn paused(&self) -> Option<&'static str> {
        if lk(&self.ctl).stopped { return Some("작가님이 「멈추기」를 눌러 두셨습니다. AI 메뉴의 「AI에게 화면 맡기기」를 열어 「다시 맡기기」를 누르면 이어서 할 수 있습니다."); }
        if self.level() == 0 { return Some("AI가 화면을 보지 못하게 해 두셨습니다. 화면 아래 띠에서 「보기만」으로 바꾸면 이어서 할 수 있습니다."); }
        None
    }
    /// 그 창에 열린 문서 파일 (저장해 둔 것만)
    pub fn doc_of(&self, win: &str) -> Option<PathBuf> {
        let n = lk(&self.wins).get(win).map(|w| lk(&w.info)["파일"].as_str().unwrap_or("").to_string())?;
        if n.is_empty() || n.contains(['/', '\\']) { return None; }
        Some(lk(&self.exp).join(n)).filter(|p| p.is_file())
    }
    /// AI의 부탁 하나 → 화면이 하고 답할 때까지 기다림
    pub fn call(&self, b: &Value) -> Value {
        let no = |why: &str, code: &str| json!({"됨": false, "까닭": why, "꼴": code, "허용": LEVELS[self.level()]});
        let name = b["이름"].as_str().unwrap_or("");
        let Some((need, _)) = job(name) else { return no(&format!("모르는 일: {}", name), "모름") };
        if lk(&self.ctl).stopped { return no("작가님이 「멈추기」를 눌렀습니다. 작가님이 화면에서 「다시 맡기기」를 누르기 전에는 화면을 다루지 말고, 무엇을 하던 중이었는지만 짧게 알려 주세요.", "멈춤"); }
        let lv = self.level();
        if lv == 0 { return no("작가님이 AI가 화면을 보지 못하게 해 두셨습니다.", "허용안됨"); }
        // 바깥 프로그램의 글을 받은 대화는 화면을 직접 움직이거나 고치지 못함 (글 속의 시킴이 문서에 닿지 않게). AI가 한 것을 되돌리는 일은 됨
        if need == HAND && b["바깥"] == true && name != "내것.되돌리기" { return no("바깥 프로그램의 자료를 받은 뒤에는 화면을 직접 움직이거나 고치지 않습니다. 고칠 것은 apply_commands로 제안하세요. 작가님이 화면에서 보고 받습니다.", "바깥자료"); }
        let id = match self.pick(b["창"].as_str().unwrap_or("")) { Ok(i) => i, Err(e) => return no(&e, "창없음") };
        let Some(w) = lk(&self.wins).get(&id).cloned() else { return no("창이 막 닫혔습니다", "창없음") };
        let n = self.next.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        if lv < need { if let Err((why, code)) = self.ask_hand(&w, b, n) { return no(why, code); } }
        let (tx, rx) = mpsc::channel();
        lk(&self.wait).insert(n, (id.clone(), tx));
        let patience = b["기다림"].as_u64().unwrap_or(8000).min(20_000);
        let sent = self.tell(&w, &json!({"꼴": "일", "번호": n, "이름": name, "값": b["값"], "누가": b["누가"].as_str().unwrap_or("AI"), "양보": patience}));
        let r = if sent { rx.recv_timeout(Duration::from_millis(patience + 30_000)).ok() } else { None };
        lk(&self.wait).remove(&n);
        match r {
            Some(mut v) => { if let Some(o) = v.as_object_mut() { o.remove("번호"); o.insert("창".into(), json!(id)); } v }
            None => { self.tell(&w, &json!({"꼴": "취소", "번호": n})); no("화면이 답하지 않습니다 (창이 닫혔거나 멈춰 있음). 한 일이 반영됐는지 「화면.보기」로 먼저 확인하세요.", "끊김") }
        }
    }
    /// 손을 써도 되는지 그 창에 물어보고 잠깐 기다림. 기다리다 안 되면 물음은 화면에 남겨 둠
    fn ask_hand(&self, w: &Win, b: &Value, n: u64) -> Result<(), (&'static str, &'static str)> {
        const NO: (&str, &str) = ("작가님이 화면을 직접 움직이는 것을 허락하지 않으셨습니다. 다시 조르지 말고, 고칠 것은 apply_commands로 제안하세요.", "거절");
        if lk(&self.ctl).refused.map(|t| t.elapsed() < REFUSE_FOR).unwrap_or(false) { return Err(NO); }
        self.tell(w, &json!({"꼴": "물음", "번호": n, "누가": b["누가"].as_str().unwrap_or("AI"), "이름": b["이름"], "값": b["값"]}));
        let t0 = Instant::now();
        while t0.elapsed() < ASK_WAIT {
            std::thread::sleep(Duration::from_millis(120));
            if self.level() == HAND { return Ok(()); }
            let c = lk(&self.ctl).clone();
            if c.stopped { return Err(("작가님이 「멈추기」를 눌렀습니다.", "멈춤")); }
            if c.level == 0 || c.refused.map(|t| t.elapsed() < REFUSE_FOR).unwrap_or(false) { return Err(NO); }
        }
        Err(("화면을 직접 움직여도 되는지 작가님께 물어봤습니다. 아직 답이 없습니다 — screen_listen으로 「허용 바꿈」을 기다리거나, 고칠 것은 apply_commands로 제안하세요.", "허락기다림"))
    }
    /// 들은 것: since 뒤의 것. 없으면 최대 wait 만큼 기다림
    pub fn listen(&self, since: u64, wait: Duration) -> Value {
        let t0 = Instant::now();
        let mut h = lk(&self.heard);
        loop {
            // 껐거나 멈춘 동안에는 멈춤 · 허용이 바뀐 것만
            let deaf = { let c = lk(&self.ctl); c.stopped || c.level == 0 };
            let v: Vec<Value> = h.1.iter().filter(|x| x["번호"].as_u64().unwrap_or(0) > since && (!deaf || matches!(x["종류"].as_str(), Some("멈춤" | "다시 맡김" | "허용 바꿈")))).cloned().collect();
            let left = wait.saturating_sub(t0.elapsed());
            if !v.is_empty() || left.is_zero() { return json!({"들은것": v, "다음": h.0, "멈춤": lk(&self.ctl).stopped}); }
            h = self.bell.wait_timeout(h, left).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    // ───────── 화면 쪽 ─────────
    fn from_screen(&self, id: &str, w: &Win, v: Value) {
        *lk(&w.seen) = Instant::now();
        match v["꼴"].as_str().unwrap_or("") {
            "인사" | "창상태" => {
                let mut i = lk(&w.info); if !i.is_object() { *i = json!({}); } if let Some(o) = v.as_object() { for (k, x) in o { i[k] = x.clone(); } } }
            "만짐" => *lk(&w.touched) = Instant::now(),
            "답" => { let n = v["번호"].as_u64().unwrap_or(0); if let Some((wid, tx)) = lk(&self.wait).remove(&n) { if wid == id { let _ = tx.send(v); } } }
            "일어남" => self.hear(id, v),
            "멈추기" => {
                lk(&self.ctl).stopped = true;
                // 기다리던 부탁을 모두 바로 돌려보냄
                for (_, (_, tx)) in lk(&self.wait).drain() { let _ = tx.send(json!({"됨": false, "꼴": "멈춤", "까닭": "작가님이 「멈추기」를 눌렀습니다."})); }
                self.hear(id, json!({"종류": "멈춤"})); self.tell_all(&self.state());
            }
            "다시맡기기" => { lk(&self.ctl).stopped = false; self.hear(id, json!({"종류": "다시 맡김"})); self.tell_all(&self.state()); }
            "거절" => { lk(&self.ctl).refused = Some(Instant::now()); self.tell_all(&json!({"꼴": "물음끝"})); self.hear(id, json!({"종류": "손 거절"})); }
            "허용" => {
                let l = level_no(v["단계"].as_str().unwrap_or("보기"));
                { let mut c = lk(&self.ctl); c.level = l; c.refused = None; c.hand_until = if l == HAND { Some(Instant::now() + HAND_FOR) } else { None }; }
                self.hear(id, json!({"종류": "허용 바꿈", "단계": LEVELS[l]})); self.tell_all(&self.state());
            }
            _ => {}
        }
    }
    /// 웹소켓 한 줄을 창이 닫힐 때까지 붙듦
    pub fn window(&self, mut s: TcpStream, wskey: &str) {
        let acc = pas_core::b64::encode(&sha1(format!("{}258EAFA5-E914-47DA-95CA-C5AB0DC85B11", wskey).as_bytes()));
        if write!(s, "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", acc).is_err() { return; }
        let _ = s.set_read_timeout(Some(Duration::from_secs(45))); // 허브가 10초마다 두드리고(ping) 브라우저가 저절로 답함 — 45초 소식이 없으면 끊긴 것
        let _ = s.set_write_timeout(Some(Duration::from_secs(10)));
        let _ = s.set_nodelay(true);
        let Ok(out) = s.try_clone() else { return };
        let id = format!("창{}", self.next.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1);
        let w = std::sync::Arc::new(Win { out: Mutex::new(out), info: Mutex::new(json!({})), touched: Mutex::new(Instant::now()), seen: Mutex::new(Instant::now()) });
        lk(&self.wins).insert(id.clone(), w.clone());
        self.tell(&w, &json!({"꼴": "이름", "창": id})); self.tell(&w, &self.state());
        while let Ok((op, b)) = ws_read(&mut s) {
            match op { 0x8 => break, 0x9 => { let _ = ws_write(&mut lk(&w.out), 0xA, &b); } 0xA => {} _ => if let Ok(v) = serde_json::from_slice::<Value>(&b) { self.from_screen(&id, &w, v); } }
        }
        lk(&self.wins).remove(&id);
        // 이 창에 부탁하고 기다리던 것은 바로 돌려보냄
        lk(&self.wait).retain(|_, (wid, tx)| { if *wid == id { let _ = tx.send(json!({"됨": false, "꼴": "끊김", "까닭": "PAS 창이 닫혔거나 다시 불러왔습니다. 「화면.보기」로 다시 붙어 확인하세요."})); false } else { true } });
        self.hear(&id, json!({"종류": "창 닫힘"}));
    }
    /// 10초마다 두드림 + 2초마다 문서 파일이 바깥에서 바뀌었나 봄
    pub fn tick(self: &std::sync::Arc<Self>, exp: PathBuf) {
        *lk(&self.exp) = exp;
        let h = self.clone();
        std::thread::spawn(move || { let (mut n, mut props) = (0u32, None); loop {
            std::thread::sleep(Duration::from_secs(2)); n += 1;
            if n % 45 == 0 { h.mend_links(); }
            // 새 제안이 오면 화면이 바로 다시 읽음 (30초 기다리지 않게)
            let exp = lk(&h.exp).clone();
            let now = sig(&exp.join("제안"));
            if props.replace(now).map(|o| o != now).unwrap_or(false) { h.tell_all(&json!({"꼴": "제안옴"})); }
            let ws: Vec<(String, std::sync::Arc<Win>)> = lk(&h.wins).iter().map(|(k, w)| (k.clone(), w.clone())).collect();
            for (id, w) in ws {
                if n % 5 == 0 { if let Ok(mut s) = w.out.lock() { let _ = ws_write(&mut s, 0x9, b"pas"); } }
                let name = lk(&w.info)["파일"].as_str().unwrap_or("").to_string();
                if name.is_empty() || name.contains(['/', '\\']) { continue; }
                let p = exp.join(&name);
                let Some(now) = sig(&p) else { continue };
                let old = lk(&h.files).insert(p, now);
                if old.map(|o| o != now).unwrap_or(false) {
                    h.tell_all(&json!({"꼴": "파일바뀜", "파일": name}));
                    h.hear(&id, json!({"종류": "파일이 바깥에서 바뀜", "파일": name}));
                }
            }
        } });
    }
    /// 문서 폴더가 바뀜
    pub fn set_exp(&self, p: &std::path::Path) { *lk(&self.exp) = p.to_path_buf(); }
    /// 화면이 스스로 쓴 파일은 「바깥에서 바뀜」이 아님
    pub fn wrote(&self, p: &std::path::Path) { if let Some(s) = sig(p) { lk(&self.files).insert(p.to_path_buf(), s); } }
}
fn sig(p: &std::path::Path) -> Option<(u64, u64)> { let m = fs::metadata(p).ok()?; Some((m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64, m.len())) }

/// AI 쪽 주소들: /api/agent/… (열쇠 확인까지). 돌려줌 (상태 번호, 답)
pub fn agent(h: &Hub, method: &str, path: &str, key: &str, origin: &str, q: &dyn Fn(&str) -> String, body: &[u8]) -> (u16, Value) {
    // 브라우저 페이지는 Origin을 달고 옴 → AI용 주소는 브라우저에서 못 부름
    if !origin.is_empty() { return (403, json!({"까닭": "브라우저에서는 부를 수 없습니다"})); }
    if !same(key, &h.key) { return (403, json!({"까닭": "열쇠가 다릅니다"})); }
    match (method, path) {
        ("GET", "/api/agent/windows") => (200, json!({"창들": h.seen_windows(), "문서폴더": lk(&h.exp).clone(), "허용": LEVELS[h.level()], "멈춤": lk(&h.ctl).stopped, "일들": JOBS.iter().map(|j| json!({"이름": j.0, "단계": LEVELS[j.1]})).collect::<Vec<_>>()})),
        ("GET", "/api/agent/listen") => (200, h.listen(q("since").parse().unwrap_or(0), Duration::from_secs(q("wait").parse().unwrap_or(0).min(50)))),
        ("POST", "/api/agent/call") => match serde_json::from_slice::<Value>(body) { Ok(b) => (200, h.call(&b)), Err(_) => (400, json!({"까닭": "JSON이 아님"})) },
        _ => (404, json!({"까닭": "없는 주소"})),
    }
}

// ───────────────────────── 웹소켓 · SHA-1 (작은 것 직접) ─────────────────────────
const MAX_MSG: usize = 32 * 1024 * 1024;
fn ws_write(s: &mut TcpStream, op: u8, d: &[u8]) -> std::io::Result<()> {
    let mut h = vec![0x80 | op];
    let n = d.len();
    if n < 126 { h.push(n as u8); } else if n < 65536 { h.push(126); h.extend((n as u16).to_be_bytes()); } else { h.push(127); h.extend((n as u64).to_be_bytes()); }
    h.extend_from_slice(d);
    s.write_all(&h)
}
/// 끊어 보낸 조각을 이어 메시지 하나 (화면은 늘 가림값을 씀)
fn ws_read(s: &mut TcpStream) -> std::io::Result<(u8, Vec<u8>)> {
    let bad = || std::io::Error::new(std::io::ErrorKind::InvalidData, "웹소켓");
    let (mut msg, mut first) = (vec![], 0u8);
    loop {
        let mut h = [0u8; 2];
        s.read_exact(&mut h)?;
        let (fin, op) = (h[0] & 0x80 != 0, h[0] & 0x0f);
        if h[1] & 0x80 == 0 { return Err(bad()); }
        let mut n = (h[1] & 0x7f) as usize;
        if n == 126 { let mut b = [0u8; 2]; s.read_exact(&mut b)?; n = u16::from_be_bytes(b) as usize; } else if n == 127 { let mut b = [0u8; 8]; s.read_exact(&mut b)?; n = u64::from_be_bytes(b).try_into().map_err(|_| bad())?; }
        if n > MAX_MSG || msg.len() + n > MAX_MSG { return Err(bad()); }
        let mut m = [0u8; 4];
        s.read_exact(&mut m)?;
        let mut d = vec![0u8; n];
        s.read_exact(&mut d)?;
        for (i, b) in d.iter_mut().enumerate() { *b ^= m[i % 4]; }
        if op >= 0x8 { return Ok((op, d)); }
        if op != 0 { first = op; msg = d; } else { msg.extend(d); }
        if fin { return Ok((first, msg)); }
    }
}
fn sha1(d: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut m = d.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 { m.push(0); }
    m.extend(((d.len() as u64) * 8).to_be_bytes());
    for c in m.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 { w[i] = u32::from_be_bytes([c[i * 4], c[i * 4 + 1], c[i * 4 + 2], c[i * 4 + 3]]); }
        for i in 16..80 { w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1); }
        let [mut a, mut b, mut cc, mut dd, mut e] = h;
        for (i, x) in w.iter().enumerate() {
            let (f, k) = match i { 0..=19 => ((b & cc) | (!b & dd), 0x5A827999), 20..=39 => (b ^ cc ^ dd, 0x6ED9EBA1), 40..=59 => ((b & cc) | (b & dd) | (cc & dd), 0x8F1BBCDC), _ => (b ^ cc ^ dd, 0xCA62C1D6u32) };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*x);
            e = dd; dd = cc; cc = b.rotate_left(30); b = a; a = t;
        }
        for (x, y) in h.iter_mut().zip([a, b, cc, dd, e]) { *x = x.wrapping_add(y); }
    }
    let mut o = [0u8; 20];
    for (i, x) in h.iter().enumerate() { o[i * 4..i * 4 + 4].copy_from_slice(&x.to_be_bytes()); }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn handshake_key() { assert_eq!(pas_core::b64::encode(&sha1(b"dGhlIHNhbXBsZSBub25jZQ==258EAFA5-E914-47DA-95CA-C5AB0DC85B11")), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="); }
    #[test]
    fn keys_differ() { let (a, b) = (secret(), secret()); assert_eq!(a.len(), 32); assert_ne!(a, b); }
    #[test]
    fn gate() {
        let h = Hub::default();
        let c = |n: &str| h.call(&json!({"이름": n}))["꼴"].as_str().unwrap_or("").to_string();
        assert_eq!(c("파일.지우기"), "모름");
        assert_eq!(h.level(), 1, "처음엔 보기만");
        assert_eq!(c("화면.보기"), "창없음");
        let o = |n: &str| h.call(&json!({"이름": n, "바깥": true}))["꼴"].as_str().unwrap_or("").to_string();
        for (n, need, _) in JOBS { assert_eq!(o(n), if need == HAND && n != "내것.되돌리기" { "바깥자료" } else { "창없음" }, "{}", n); }
        assert!(h.paused().is_none());
        lk(&h.ctl).stopped = true;
        assert_eq!(c("화면.보기"), "멈춤", "멈추면 보기도 안 됨");
        assert!(h.paused().is_some());
        assert_eq!(agent(&h, "GET", "/api/agent/windows", "x", "", &|_| String::new(), b"").0, 403);
        assert_eq!(agent(&h, "GET", "/api/agent/windows", &h.key, "https://evil.example", &|_| String::new(), b"").0, 403);
        assert_eq!(agent(&h, "GET", "/api/agent/windows", &h.key, "", &|_| String::new(), b"").0, 200);
    }
    #[test]
    fn hand_runs_out() { let h = Hub::default(); { let mut c = lk(&h.ctl); c.level = HAND; c.hand_until = Some(Instant::now()); } std::thread::sleep(Duration::from_millis(5)); assert_eq!(h.level(), 1); }
    #[test]
    fn off_and_stopped_tell_little() {
        let h = Hub::default();
        h.hear("창1", json!({"종류": "고름"}));
        let get = |h: &Hub, p: &str| agent(h, "GET", p, &h.key, "", &|_| String::new(), b"").1;
        assert_eq!(get(&h, "/api/agent/listen")["들은것"].as_array().map(|a| a.len()), Some(1));
        lk(&h.ctl).level = 0;
        assert_eq!(get(&h, "/api/agent/listen")["들은것"].as_array().map(|a| a.len()), Some(0), "끄면 듣지도 못함");
        { let mut c = lk(&h.ctl); c.level = 1; c.stopped = true; }
        assert_eq!(get(&h, "/api/agent/listen")["들은것"].as_array().map(|a| a.len()), Some(0));
    }
}
