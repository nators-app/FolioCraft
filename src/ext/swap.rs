//! 바깥 프로그램과 주고받는 폴더. 원본 길은 알려 주지 않고 사본만 넣어 줌.
//! AI 는 파일을 이렇게 가리킴: {"$doc": "추가그림/a.png"}(문서 폴더 것) · {"$source": "02-…/x.dwg"}(자료소스 것) · {"$new": "b.png"}(만들 파일) · {"$got": "b.png"}(아까 만든 파일).
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const MAX_IN: u64 = 512 << 20;
/// all = 읽게 할 폴더, input = 우리가 넣는 곳, output = 프로그램이 쓰는 곳
#[derive(Debug)]
pub struct Swap { pub all: PathBuf, pub input: PathBuf, pub output: PathBuf }
const ALIVE: &str = "in-use";
/// 앞서 갑자기 끝난 연결이 남긴 사본 치우기: 우리가 이름 붙인 폴더 가운데 30분 넘게 안 쓴 것만
pub fn tidy(home: &Path) {
    for e in std::fs::read_dir(home.join("exchange")).into_iter().flatten().flatten().flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten()) {
        let ours = e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit() || b == b'-') && e.file_type().map(|t| t.is_dir()).unwrap_or(false);
        let old = std::fs::metadata(e.path().join(ALIVE)).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).map(|d| d > Duration::from_secs(1800)).unwrap_or(false);
        if ours && old { let _ = std::fs::remove_dir_all(e.path()); }
    }
}
/// 다 쓰면 사본을 남기지 않음 (우리가 만든 폴더만)
impl Drop for Swap { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.all); } }
pub struct From { pub doc: Option<PathBuf>, pub source: Option<PathBuf> }

impl Swap {
    /// PAS\exchange\<이름표>\<번호>
    pub fn make(home: &Path, id: &str) -> Result<Swap, String> {
        tidy(home);
        let base = home.join("exchange").join(id);
        let ms = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let all = base.join(format!("{}-{}", std::process::id(), ms));
        let s = Swap { input: all.join("in"), output: all.join("out"), all };
        for d in [&s.input, &s.output] { std::fs::create_dir_all(d).map_err(|e| format!("주고받는 폴더를 만들지 못했습니다: {}", e))?; }
        s.touch();
        Ok(s)
    }
    /// 아직 쓰는 중이라는 표시 (부를 때마다)
    pub fn touch(&self) { let _ = std::fs::write(self.all.join(ALIVE), b""); }
    /// 인자 속 {읽는폴더} · {쓰는폴더} 채우기
    pub fn fill(&self, a: &str) -> String { a.replace("{읽는폴더}", &self.all.to_string_lossy()).replace("{쓰는폴더}", &self.output.to_string_lossy()) }

    /// 부름의 값에서 파일 표시를 진짜 길로. 길을 글로 바로 적은 것은 거절
    pub fn args(&self, v: &Value, from: &From, depth: usize) -> Result<Value, String> {
        if depth > 40 { return Err("값이 너무 깊게 겹쳐 있습니다".into()); }
        Ok(match v {
            Value::Object(o) => {
                if let (1, Some((k, x))) = (o.len(), o.iter().next()) {
                    if k.starts_with('$') && ["$doc", "$source", "$new", "$got"].contains(&k.as_str()) {
                        let r = x.as_str().ok_or(format!("{} 에는 파일 이름을 글로 적어 주세요", k))?;
                        return Ok(Value::String(self.file(k, r, from)?.to_string_lossy().to_string()));
                    }
                }
                let mut m = serde_json::Map::new();
                for (k, x) in o { m.insert(k.clone(), self.args(x, from, depth + 1)?); }
                Value::Object(m)
            }
            Value::Array(l) => Value::Array(l.iter().map(|x| self.args(x, from, depth + 1)).collect::<Result<_, _>>()?),
            Value::String(s) if pathish(s) => return Err(format!("파일 경로 「{}」를 바로 적을 수 없습니다. {{\"$doc\": \"문서 폴더 안 파일\"}} · {{\"$source\": \"자료소스 안 파일\"}} · {{\"$new\": \"만들 파일 이름\"}} · {{\"$got\": \"아까 만든 파일\"}} 로 적어 주세요", s.chars().take(80).collect::<String>())),
            x => x.clone(),
        })
    }
    fn file(&self, k: &str, r: &str, from: &From) -> Result<PathBuf, String> {
        let bad = || format!("파일 이름 「{}」을(를) 쓸 수 없습니다", r);
        if k == "$new" || k == "$got" {
            let n = name(r).ok_or_else(bad)?;
            let p = self.output.join(&n);
            if k == "$got" && !(p.is_file() && inside(&self.output, &p)) { return Err(format!("「{}」 파일이 아직 없습니다", r)); }
            return Ok(p);
        }
        let base = if k == "$doc" { from.doc.clone().ok_or("path(문서 경로)를 함께 주세요")? } else { from.source.clone().ok_or("자료소스 폴더를 알 수 없습니다")? };
        let p = crate::web::safe_join(&base, r).ok_or_else(bad)?;
        if !p.is_file() || !inside(&base, &p) { return Err(format!("「{}」 파일을 찾지 못했습니다", r)); }
        let len = p.metadata().map(|m| m.len()).map_err(|e| e.to_string())?;
        if len > MAX_IN { return Err(format!("「{}」 파일이 너무 큽니다 (512MB까지)", r)); }
        let n = p.file_name().and_then(|n| name(&n.to_string_lossy())).ok_or_else(bad)?;
        // 이름이 같은 다른 파일과 섞이지 않게 원래 자리마다 폴더를 나눔
        let d = self.input.join(format!("{:08x}", p.to_string_lossy().bytes().fold(0x811c9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x01000193))));
        std::fs::create_dir_all(&d).and_then(|_| std::fs::copy(&p, d.join(&n))).map_err(|e| format!("「{}」 사본을 만들지 못했습니다: {}", r, e))?;
        Ok(d.join(n))
    }
    /// 쓰는 폴더의 파일 → (크기, 때)
    pub fn seen(&self) -> BTreeMap<PathBuf, (u64, Option<SystemTime>)> { let mut m = BTreeMap::new(); look(&self.output, 0, &mut m); m }
    /// 부르기 전과 견줘 새로 생기거나 바뀐 파일 (폴더 밖을 가리키는 연결은 뺌)
    pub fn fresh(&self, before: &BTreeMap<PathBuf, (u64, Option<SystemTime>)>) -> Vec<PathBuf> { self.seen().into_iter().filter(|(p, x)| before.get(p) != Some(x) && inside(&self.output, p)).map(|x| x.0).collect() }
}
fn look(d: &Path, depth: usize, m: &mut BTreeMap<PathBuf, (u64, Option<SystemTime>)>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten().take(2000) {
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() { if depth < 4 { look(&e.path(), depth + 1, m); } } else if t.is_file() { if let Ok(x) = e.metadata() { m.insert(e.path(), (x.len(), x.modified().ok())); } }
    }
}
/// 폴더 없는 안전한 파일 이름
fn name(r: &str) -> Option<String> {
    let r = r.trim();
    let bad = r.is_empty() || r.starts_with('.') || r.ends_with('.') || r.chars().count() > 120 || r.chars().any(|c| c.is_control() || "/\\:*?\"<>|".contains(c));
    let stem = r.split('.').next().unwrap_or("").to_lowercase();
    let dev = ["con", "prn", "aux", "nul"].contains(&stem.as_str()) || (stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt")) && stem.as_bytes()[3].is_ascii_digit());
    (!bad && !dev).then(|| r.to_string())
}
/// 글이 파일 길 · 주소처럼 생겼는가
fn pathish(s: &str) -> bool {
    let t = s.trim_start().trim_start_matches(['"', '\'']);
    let b = t.as_bytes();
    let l = t.to_lowercase();
    (b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')) || (t.len() > 1 && t.starts_with(['/', '\\'])) || t.starts_with("~/") || t.starts_with("~\\") || t.starts_with('%') && t.contains("%\\")
        || ["file:", "http:", "https:", "ftp:"].iter().any(|p| l.starts_with(p)) || t.split(['/', '\\']).any(|x| x == "..")
        || drive(&l)
}
/// 글 가운데 끼운 드라이브 길 (예: 「저장 c:\x」)
fn drive(l: &str) -> bool { let b = l.as_bytes(); (1..b.len().saturating_sub(2)).any(|i| !b[i - 1].is_ascii_alphanumeric() && b[i].is_ascii_lowercase() && b[i + 1] == b':' && b[i + 2] == b'\\') }
pub fn inside(root: &Path, p: &Path) -> bool { match (root.canonicalize(), p.canonicalize()) { (Ok(r), Ok(p)) => p.starts_with(&r) && p != r, _ => false } }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_marked_files_go_out() {
        let t = std::env::temp_dir().join(format!("pas_swap_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let doc = t.join("doc"); std::fs::create_dir_all(doc.join("추가그림")).unwrap();
        std::fs::write(doc.join("추가그림/a.png"), b"x").unwrap(); std::fs::write(t.join("비밀.txt"), b"s").unwrap();
        let s = Swap::make(&t.join("PAS"), "x").unwrap(); let f = From { doc: Some(doc.clone()), source: None };
        let v = s.args(&json!({"path": {"$doc": "추가그림/a.png"}, "out": {"$new": "b.png"}, "n": [1, "글 a: b"]}), &f, 0).unwrap();
        let p = PathBuf::from(v["path"].as_str().unwrap());
        assert!(inside(&s.input, &p) && !v["path"].as_str().unwrap().contains("추가그림") && v["n"][1] == "글 a: b");
        assert_eq!(PathBuf::from(v["out"].as_str().unwrap()), s.output.join("b.png"));
        for bad in [json!({"$doc": "../비밀.txt"}), json!({"$doc": "없음.png"}), json!({"$source": "a"}), json!({"$new": "../b.png"}), json!({"$new": "NUL.png"}), json!({"$got": "b.png"}), json!("C:\\Users\\x"), json!("/etc/passwd"), json!("a/../../b"), json!("https://x.y"), json!("SAVE \"d:\\x.dwg\""), json!("\\\\srv\\x"), json!("%APPDATA%\\x")] { assert!(s.args(&json!({"a": [bad.clone()]}), &f, 0).is_err(), "{}", bad); }
        for good in ["M0 0L1 1", "1:100", "<svg xmlns=\"http://www.w3.org/2000/svg\"/>", "50% / 20%", "/"] { assert!(s.args(&json!(good), &f, 0).is_ok(), "{}", good); }
        // 오래된 사본만 치움
        let old = Swap::make(&t.join("PAS"), "y").unwrap(); let keep = old.all.clone(); std::mem::forget(old);
        let f0 = std::fs::OpenOptions::new().write(true).open(keep.join(ALIVE)).unwrap(); f0.set_modified(SystemTime::now() - Duration::from_secs(4000)).unwrap(); drop(f0);
        tidy(&t.join("PAS")); assert!(!keep.exists() && s.all.exists());
        let b = s.seen(); std::fs::write(s.output.join("b.png"), b"y").unwrap(); assert_eq!(s.fresh(&b).len(), 1); assert!(s.args(&json!({"$got": "b.png"}), &f, 0).is_ok());
        #[cfg(unix)] { std::os::unix::fs::symlink(t.join("비밀.txt"), s.output.join("c.png")).unwrap(); assert_eq!(s.fresh(&b).len(), 1); std::os::unix::fs::symlink(t.join("비밀.txt"), doc.join("l.txt")).unwrap(); assert!(s.args(&json!({"$doc": "l.txt"}), &f, 0).is_err()); }
        let _ = std::fs::remove_dir_all(&t);
    }
}
