//! 200~300장 문서도 금방 열리게 — 화면에는 그림 · 큰 도형을 싣지 않고 이름만 보내, 필요할 때 받아 가게 함
//! - 큰 도형(SVG): 「@지문」만 싣고 알맹이는 여기 한 벌 (지문은 화면 pool.rs 와 같은 셈)
//! - 그림: 파일 자리만 기억해 두고 /img/<이름> 으로 내줌
//! 저장할 때는 쓰기 직전에 알맹이를 도로 넣으므로 .pas.json 형식은 그대로. 혼자 열리는 시안 HTML에도 모두 넣음
use base64::Engine;
use md5::{Digest, Md5};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

/// 이보다 작은 도형은 그대로 둠 (pool.rs MIN 과 같음)
const MIN: usize = 1200;

/// 아직 자르지 않은 그림의 주소 끝에 붙는 표: 화면이 이런 그림만 셋씩 부름 (imgq.rs). 이미 잘라 둔 것은 바로 나가므로 붙이지 않음
pub const SLOW: &str = "?w";
/// 화면이 불러 지금 만드는 그림의 수
static ASKED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
struct Asked;
impl Asked { fn new() -> Asked { ASKED.fetch_add(1, std::sync::atomic::Ordering::SeqCst); Asked } }
impl Drop for Asked { fn drop(&mut self) { ASKED.fetch_sub(1, std::sync::atomic::Ordering::SeqCst); } }
/// 뒤에서 미리 만드는 일은 화면이 부른 그림에 자리를 내줌
pub fn give_way() { while ASKED.load(std::sync::atomic::Ordering::SeqCst) > 0 { std::thread::sleep(std::time::Duration::from_millis(50)); } }

/// 화면에 내줄 그림 파일
#[derive(Clone)]
pub struct Pic { pub path: PathBuf, pub w: u32, pub h: u32, pub id: String,
    /// 아직 자르지 않은 그림: 부를 때(또는 뒤에서) 만듦
    pub todo: Option<Arc<dyn Fn() -> Result<(), String> + Send + Sync>> }
impl std::fmt::Debug for Pic { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{}", self.path.display()) } }
impl Pic {
    /// 파일 바이트와 종류 (아직이면 지금 만듦)
    pub fn read(&self) -> io::Result<(&'static str, Vec<u8>)> {
        { let _w = self.todo.as_ref().filter(|_| !self.path.exists()).map(|_| Asked::new()); self.make()?; }
        let b = std::fs::read(&self.path)?;
        Ok((kind_of(&b), b))
    }
    pub fn make(&self) -> io::Result<()> { match &self.todo { Some(f) if !self.path.exists() => f().map_err(io::Error::other), _ => Ok(()) } }
}
fn kind_of(b: &[u8]) -> &'static str { if b.starts_with(b"\x89PNG") { "png" } else if b.len() > 12 && &b[8..12] == b"WEBP" { "webp" } else { "jpeg" } }
/// 크기만 셈해 두고 나중에 만들 그림
pub fn later(path: &Path, w: u32, h: u32, f: impl Fn() -> Result<(), String> + Send + Sync + 'static) -> Pic {
    let p = Pic { path: path.to_path_buf(), w, h, id: name(&format!("{}|나중", path.display())), todo: Some(Arc::new(f)) };
    store().pics.insert(p.id.clone(), p.clone());
    p
}
fn name(s: &str) -> String { Md5::digest(s.as_bytes()).iter().map(|b| format!("{:02x}", b)).collect() }

#[derive(Default)]
struct Store { svg: HashMap<String, Arc<String>>, pics: HashMap<String, Pic> }
static STORE: LazyLock<Mutex<Store>> = LazyLock::new(Default::default);
fn store() -> MutexGuard<'static, Store> { STORE.lock().unwrap_or_else(|e| e.into_inner()) }

pub fn hash(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
    format!("@{:016x}{:x}", h, s.len())
}
fn is_ref(s: &str) -> bool { s.len() > 17 && s.len() < 40 && s.starts_with('@') && s[1..].bytes().all(|c| c.is_ascii_hexdigit()) }
pub fn svg(h: &str) -> Option<Arc<String>> { store().svg.get(h).cloned() }

// ───────────────────────── 도형 ─────────────────────────
fn big(d: &mut Value) -> Option<&mut String> {
    if d.get("종류").and_then(|v| v.as_str()) != Some("도형") { return None; }
    match d.get_mut("svg") { Some(Value::String(s)) if s.len() >= MIN => Some(s), _ => None }
}
fn of_plan<'a>(plan: &'a mut Value, out: &mut Vec<&'a mut String>) {
    let Some(ps) = plan.get_mut("쪽").and_then(|v| v.as_array_mut()) else { return };
    for b in ps.iter_mut().filter_map(|p| p.get_mut("블록").and_then(|b| b.as_array_mut())).flatten() {
        if let Some(s) = b.get_mut("자료").and_then(big) { out.push(s); }
    }
}
/// 문서(PAS 문서 · 배치표) 속 큰 도형을 이름으로 바꾸고 알맹이는 챙겨 둠
pub fn collapse(v: &mut Value) {
    // 바탕 지문은 알맹이까지 셈한 것이라, 바꾸기 전과 같은 답이 나오게 옮겨 적음
    let same = v.get("PAS문서").is_some() && v["바탕"].is_object() && v["바탕"]["지문"].as_str().map(|s| !s.is_empty() && s == pas_core::util::base_sig(&v["배치표"])).unwrap_or(false);
    let mut l: Vec<&mut String> = vec![];
    if v.get("PAS문서").is_some() {
        for (k, x) in v.as_object_mut().into_iter().flatten() {
            if k == "배치표" { of_plan(x, &mut l); }
            else if k == "편집" { if let Some(m) = x.get_mut("dat").and_then(|d| d.as_object_mut()) { for d in m.values_mut() { if let Some(s) = big(d) { l.push(s); } } } }
        }
    } else { of_plan(v, &mut l); }
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 8);
    let size = l.len().div_ceil(n).max(1);
    std::thread::scope(|sc| {
        for part in l.chunks_mut(size) {
            sc.spawn(move || for s in part.iter_mut() {
                let h = hash(s);
                let body = std::mem::replace(*s, h.clone());
                store().svg.entry(h).or_insert_with(|| Arc::new(body));
            });
        }
    });
    if same { let s = pas_core::util::base_sig(&v["배치표"]); v["바탕"]["지문"] = json!(s); }
}
struct Fnv(u64);
impl Write for Fnv {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> { for c in b { self.0 ^= *c as u64; self.0 = self.0.wrapping_mul(0x100000001b3); } Ok(b.len()) }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}
/// 화면이 셈하던 바탕 지문(save.rs base_sig)과 같은 값 — 도형 알맹이를 넣어서 셈.
/// light = 화면에 보내는 배치표 글 (화면처럼 한 번 읽은 뒤 셈해야 소수점 끝자리까지 같음)
pub fn screen_sig(light: &str) -> Option<String> {
    let v: Value = serde_json::from_str(light).ok()?;
    let mut h = Fnv(0xcbf29ce484222325);
    let _ = h.write(b"[");
    for (i, p) in v["쪽"].as_array()?.iter().enumerate() {
        if i > 0 { let _ = h.write(b","); }
        let mut p = p.clone();
        for b in p.get_mut("블록").and_then(|b| b.as_array_mut()).into_iter().flatten() {
            if let Some(o) = b.as_object_mut() { o.shift_remove("보기"); } // 화면은 「보기」를 떼고 셈
            let Some(s) = b.get_mut("자료").and_then(|d| d.get_mut("svg")) else { continue };
            if let Some(r) = s.as_str().filter(|s| is_ref(s)) { let full = svg(r)?.to_string(); *s = Value::String(full); }
        }
        serde_json::to_writer(&mut h, &p).ok()?;
    }
    let _ = h.write(b"]");
    Some(format!("{:016x}", h.0))
}
/// 화면이 이름(@지문)으로 보낸 도형에 알맹이를 도로 넣음 (화면에 열린 문서를 AI가 읽을 때). 모르는 이름은 그대로 둠
pub fn fill(v: &mut Value) {
    match v {
        Value::Object(o) => { if let Some(Value::String(s)) = o.get_mut("svg") { if is_ref(s) { if let Some(x) = svg(s) { *s = x.to_string(); } } } for x in o.values_mut() { fill(x); } }
        Value::Array(l) => for x in l { fill(x); },
        _ => {}
    }
}
/// JSON 글 속 `"svg":"@지문"` 자리에 알맹이를 넣어 씀. 모르는 지문이 있으면 그 지문을 돌려줌(쓰기를 멈춤)
/// html = <script> 안에 넣는 글 (「<」를 \u003c 로)
pub fn expand(text: &[u8], out: &mut impl Write, html: bool) -> io::Result<Result<(), String>> {
    const KEY: &[u8] = b"\"svg\":";
    let mut at = 0;
    let mut from = 0;
    while let Some(i) = memmem(&text[from..], KEY) {
        let mut j = from + i + KEY.len();
        from = j;
        while text.get(j) == Some(&b' ') { j += 1; }
        if text.get(j) != Some(&b'"') || text.get(j + 1) != Some(&b'@') { continue; }
        let Some(n) = text[j + 1..].iter().take(48).position(|c| *c == b'"') else { continue };
        let Some(r) = std::str::from_utf8(&text[j + 1..j + 1 + n]).ok().filter(|r| is_ref(r)) else { continue };
        let Some(s) = svg(r) else { return Ok(Err(r.to_string())) };
        out.write_all(&text[at..j])?;
        let q = serde_json::to_string(s.as_str())?;
        out.write_all(if html { q.replace('<', "\\u003c") } else { q }.as_bytes())?;
        at = j + n + 2;
        from = at;
    }
    out.write_all(&text[at..])?;
    Ok(Ok(()))
}
fn memmem(h: &[u8], n: &[u8]) -> Option<usize> {
    let mut i = 0;
    while let Some(k) = h.get(i..)?.iter().position(|c| *c == n[0]) { i += k; if h[i..].starts_with(n) { return Some(i); } i += 1; }
    None
}
/// 화면이 가진 이름들 가운데 여기 없는 것
pub fn missing(l: &[Value]) -> Vec<String> { let s = store(); l.iter().filter_map(|x| x.as_str()).filter(|x| !s.svg.contains_key(*x)).map(String::from).collect() }

// ───────────────────────── 그림 ─────────────────────────
/// 있는 그림 파일의 크기 (앞머리만 읽음)
pub fn pic(path: &Path) -> Result<Pic, String> {
    let e = |e: io::Error| format!("{}: {}", path.display(), e);
    let m = std::fs::metadata(path).map_err(e)?;
    let (w, h) = image::ImageReader::open(path).map_err(e)?.with_guessed_format().map_err(e)?.into_dimensions().map_err(|e| format!("{}: {}", path.display(), e))?;
    let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
    let p = Pic { path: path.to_path_buf(), w, h, id: name(&format!("{}|{}|{}", path.display(), m.len(), t)), todo: None };
    store().pics.insert(p.id.clone(), p.clone());
    Ok(p)
}
pub fn find_pic(id: &str) -> Option<Pic> { store().pics.get(id).cloned() }

/// 만든 글 속 자리표 「⟦표:이름⟧」 를 f 가 쓰는 것으로 채움. svg = 큰 도형도 도로 넣음 (혼자 열리는 HTML)
pub fn fill_marks<W: Write>(text: &str, mark: &str, svg: bool, out: &mut W, mut f: impl FnMut(&str, &mut W) -> io::Result<()>) -> io::Result<()> {
    let put = |t: &str, out: &mut W| if svg { expand(t.as_bytes(), out, true)?.map_err(|r| io::Error::other(format!("도형 {} 없음", r))) } else { out.write_all(t.as_bytes()) };
    let head = format!("⟦{}:", mark);
    let mut rest = text;
    while let Some(i) = rest.find(&head) {
        put(&rest[..i], out)?;
        let t = &rest[i + head.len()..];
        let Some((n, r)) = t.split_once('⟧') else { rest = &rest[i..]; break };
        f(n, out)?;
        rest = r;
    }
    put(rest, out)
}
pub fn data_url(p: &Pic, out: &mut impl Write) -> io::Result<()> {
    let (kind, b) = p.read()?;
    write!(out, "data:image/{};base64,", kind)?;
    out.write_all(base64::engine::general_purpose::STANDARD.encode(b).as_bytes())
}
/// 다 쓴 뒤에만 자리에 놓음 (쓰다가 꺼져도 앞의 파일이 남게)
pub fn write_file(p: &Path, f: impl FnOnce(&mut io::BufWriter<std::fs::File>) -> io::Result<()>) -> io::Result<()> {
    // 여러 갈래가 같은 파일을 만들어도 섞이지 않게 임시 이름은 저마다
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let tmp = p.with_extension(format!("{}-{}.쓰는중", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let r = (|| { let mut w = io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&tmp)?); f(&mut w)?; w.flush()?; drop(w); std::fs::rename(&tmp, p) })();
    if r.is_err() { let _ = std::fs::remove_file(&tmp); }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc(svg: &str) -> Value { json!({"쪽": [{"이름": "가", "블록": [{"k": "img", "c": 0.1, "자료": {"종류": "도형", "svg": svg, "vb": [0, 0, 1, 2.5]}}, {"k": "txt", "text": "\"svg\":\"@x\""}]}]}) }
    #[test]
    fn collapse_then_expand_is_same_text() {
        let s = format!("<path d=\"{}\"/>\n<text>가 \\ 나</text>", "M0 0 ".repeat(400));
        let d = doc(&s);
        let mut v = d.clone();
        collapse(&mut v);
        let r = v["쪽"][0]["블록"][0]["자료"]["svg"].as_str().unwrap().to_string();
        assert!(is_ref(&r) && r == hash(&s));
        for (t, want) in [(v.to_string(), d.to_string()), (serde_json::to_string_pretty(&v).unwrap(), serde_json::to_string_pretty(&d).unwrap())] {
            assert!(t.len() < 1200);
            let mut o = vec![];
            expand(t.as_bytes(), &mut o, false).unwrap().unwrap();
            assert_eq!(String::from_utf8(o).unwrap(), want);
        }
        let mut o = vec![];
        expand(v.to_string().as_bytes(), &mut o, true).unwrap().unwrap();
        assert!(!String::from_utf8(o).unwrap().contains("<path"));
        assert_eq!(screen_sig(&v.to_string()).unwrap(), format!("{:016x}", { let mut h = Fnv(0xcbf29ce484222325); h.write_all(d["쪽"].to_string().as_bytes()).unwrap(); h.0 }));
    }
    #[test]
    fn unknown_name_stops_the_write() {
        let t = format!("{{\"svg\": \"@{}\"}}", "0123456789abcdef9999");
        let r = expand(t.as_bytes(), &mut vec![], false).unwrap();
        assert_eq!(r, Err("@0123456789abcdef9999".to_string()));
    }
    #[test]
    fn small_and_other_kinds_stay() {
        let mut v = doc("<line/>");
        v["쪽"][0]["블록"][1]["자료"] = json!({"종류": "개요", "svg": "x".repeat(5000)});
        let was = v.clone();
        collapse(&mut v);
        assert_eq!(v, was);
    }
    #[test]
    fn already_baked_document_keeps_its_meaning() {
        let plan = doc(&"<g/>".repeat(900));
        let sig = pas_core::util::base_sig(&plan);
        let mut v = json!({"PAS문서": 1, "바탕": {"지문": sig}, "배치표": plan, "편집": {"dat": {}}});
        collapse(&mut v);
        assert_eq!(v["바탕"]["지문"], json!(pas_core::util::base_sig(&v["배치표"])));
        let mut w = json!({"PAS문서": 1, "바탕": {"지문": "다른 것"}, "배치표": doc(&"<g/>".repeat(900)), "편집": {}});
        collapse(&mut w);
        assert_ne!(w["바탕"]["지문"], json!(pas_core::util::base_sig(&w["배치표"])));
    }
}
