//! 자동 저장 파일 하나의 문서 이름과 페이지 수 (열기 창의 목록이 뒤에서 물음).
//! 큰 문서도 값을 다 만들지 않고 훑기만 하고, 한 번 읽은 파일은 바뀔 때까지 다시 읽지 않음
use serde::de::{self, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashMap, fmt, fs, path::{Path, PathBuf}, sync::Mutex, time::SystemTime};

/// 글이면 그 글, 다른 값이면 빈 글
struct Name(String);
impl<'de> Deserialize<'de> for Name { fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> { Ok(Name(Value::deserialize(d)?.as_str().unwrap_or("").to_string())) } }
/// 배열의 길이만
struct Len(usize);
impl<'de> Deserialize<'de> for Len {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Len;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("쪽 목록") }
            fn visit_seq<A: SeqAccess<'de>>(self, mut s: A) -> Result<Len, A::Error> { let mut n = 0; while s.next_element::<IgnoredAny>()?.is_some() { n += 1; } Ok(Len(n)) }
        }
        d.deserialize_seq(V)
    }
}
/// 묶음에서 열쇠 하나만 읽고 나머지는 훑고 지나감
struct Pick<const K: usize, T>(Option<T>);
const KEYS: [&str; 2] = ["이름", "쪽"];
impl<'de, const K: usize, T: Deserialize<'de>> Deserialize<'de> for Pick<K, T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V<const K: usize, T>(std::marker::PhantomData<T>);
        impl<'de, const K: usize, T: Deserialize<'de>> Visitor<'de> for V<K, T> {
            type Value = Pick<K, T>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("묶음") }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Self::Value, A::Error> {
                let mut got = None;
                while let Some(k) = m.next_key::<String>()? { if k == KEYS[K] { got = Some(m.next_value()?); } else { m.next_value::<IgnoredAny>()?; } }
                Ok(Pick(got))
            }
        }
        d.deserialize_map(V(std::marker::PhantomData))
    }
}
struct Doc { name: String, pages: usize, made: String }
impl<'de> Deserialize<'de> for Doc {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Doc;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("PAS 문서") }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Doc, A::Error> {
                let (mut name, mut made, mut pages) = (String::new(), String::new(), None);
                while let Some(k) = m.next_key::<String>()? {
                    match k.as_str() {
                        "바탕" => name = m.next_value::<Pick<0, Name>>()?.0.map(|n| n.0).unwrap_or_default(),
                        "고친때" => made = m.next_value::<Name>()?.0,
                        "배치표" => pages = m.next_value::<Pick<1, Len>>()?.0.map(|l| l.0),
                        _ => { m.next_value::<IgnoredAny>()?; }
                    }
                }
                Ok(Doc { name, made, pages: pages.ok_or_else(|| de::Error::missing_field("쪽"))? })
            }
        }
        d.deserialize_map(V)
    }
}
fn read(b: &[u8]) -> Value {
    match serde_json::from_slice::<Doc>(b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(b)) { Ok(d) => json!({"name": d.name, "pages": d.pages, "made": d.made}), Err(_) => json!({"bad": true}) }
}
type Seen = HashMap<PathBuf, (Option<SystemTime>, u64, Value)>;
/// 파일이 없거나 읽을 수 없으면 None. 깨졌으면 {"bad": true}
pub fn of(p: &Path) -> Option<Value> {
    static SEEN: Mutex<Option<Seen>> = Mutex::new(None);
    let m = fs::metadata(p).ok().filter(|m| m.is_file())?;
    let key = (m.modified().ok(), m.len());
    if let Some((t, n, v)) = SEEN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).get(p) { if (*t, *n) == key { return Some(v.clone()); } }
    let b = fs::read(p).ok()?; // 잠깐 못 읽은 것일 수 있어 기억하지 않음
    let v = read(&b);
    // 읽는 사이에 새로 썼으면 기억하지 않음
    if fs::metadata(p).map(|m| (m.modified().ok(), m.len()) == key).unwrap_or(false) { SEEN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(p.to_path_buf(), (key.0, key.1, v.clone())); }
    Some(v)
}
/// 화면이 목록에서 본 그대로인가 (was = 그때의 때, 0 = 없던 칸)
pub fn still(p: &Path, was: u64) -> bool { if fs::symlink_metadata(p).is_ok() { was != 0 && crate::web::millis(p) == was } else { was == 0 } }
/// 방금 쓴 자동 저장이 같은 폴더의 다른 칸보다 새것이 되게 때를 맞춤.
/// 시계가 앞서 있던 PC의 파일이 섞이면 방금 쓴 것이 가장 오래된 것으로 보여 같은 칸만 되풀이해 덮던 것
pub fn newest(p: &Path) {
    let slot = |q: &Path| q.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("자동저장_")?.strip_suffix(".json")?.parse::<u32>().ok()).is_some();
    let Some(d) = p.parent() else { return };
    let top = fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|q| q != p && slot(q)).filter_map(|q| fs::metadata(q).ok()?.modified().ok()).max();
    let (Some(top), Ok(f)) = (top, fs::OpenOptions::new().write(true).open(p)) else { return };
    // 2초: 때를 2초마다만 적는 디스크(FAT)에서도 갈라지게
    if f.metadata().and_then(|m| m.modified()).map(|t| t <= top).unwrap_or(false) { let _ = f.set_modified(top + std::time::Duration::from_secs(2)); }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn name_and_pages() {
        let ok = r#"{"PAS문서":1,"바탕":{"지문":"x","이름":"가.folc"},"고친때":"20261226-102030","배치표":{"판":{"쪽":3},"쪽":[{"쪽":[]},{},{}]},"편집":{"쪽":[1]}}"#;
        assert_eq!(read(ok.as_bytes()), json!({"name": "가.folc", "pages": 3, "made": "20261226-102030"}));
        assert_eq!(read(format!("\u{feff}{ok}").as_bytes())["pages"], 3);
        assert_eq!(read(r#"{"바탕":{"이름":null},"배치표":{"쪽":[]}}"#.as_bytes()), json!({"name": "", "pages": 0, "made": ""}));
        for b in ["", "{}", "[]", &ok[..ok.len() - 3], r#"{"배치표":{"쪽":3}}"#, r#"{"배치표":7}"#] { assert_eq!(read(b.as_bytes()), json!({"bad": true}), "{b}"); }
    }
    #[test] fn written_one_is_newest_even_if_clock_was_ahead() {
        let d = std::env::temp_dir().join(format!("pas_autonew_{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let f = |i: u32| d.join(format!("자동저장_{i}.json"));
        let ahead = SystemTime::now() + std::time::Duration::from_secs(86400);
        for i in 1..=10 { fs::write(f(i), "{}").unwrap(); fs::File::options().write(true).open(f(i)).unwrap().set_modified(ahead + std::time::Duration::from_secs(i as u64)).unwrap(); }
        let mut seen = vec![];
        for _ in 0..12 { let k = (1..=10).min_by_key(|i| crate::web::millis(&f(*i))).unwrap(); fs::write(f(k), "{}").unwrap(); newest(&f(k)); seen.push(k); }
        assert_eq!(seen, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 1, 2]);
        let t = crate::web::millis(&f(3));
        assert!(still(&f(3), t) && !still(&f(3), t - 1) && !still(&f(3), 0) && still(&f(11), 0) && !still(&f(11), 5));
        fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn rereads_only_changed() {
        let p = std::env::temp_dir().join(format!("pas_autoinfo_{}.json", std::process::id()));
        assert!(of(&p).is_none());
        fs::write(&p, r#"{"배치표":{"쪽":[1]}}"#).unwrap();
        assert_eq!(of(&p).unwrap()["pages"], 1);
        fs::write(&p, r#"{"배치표":{"쪽":[1,2]}}"#).unwrap();
        assert_eq!(of(&p).unwrap()["pages"], 2);
        fs::remove_file(&p).unwrap();
    }
}
