//! v2.6.28 설정과 기억의 자리 — 작가님 말씀 「Nators-app 이라는 폴더의 하부로 프로그램 폴더를 만들어서 저장하는 구조로 적용해줘」
//! 내 문서\Nators-app\FolioCraft\ : 설정.json(화면 설정) · AI 설정.json(회사 · 모델 · 한도) · Cartea\(모든 문서에 두루 쓰는 기억) · .gitignore
//! - 웹 체험판도 같은 폴더를 같은 꼴로 씀. 그래서 모르는 칸은 남기고, 쓰기 직전에 파일이 그대로인지 다시 봄
//! - API 키 값은 여기에 적지 않음 (윈도우 자격 증명 관리자). 폴더 자리 · 바깥 프로그램 허락은 PC마다 달라 LOCALAPPDATA 그대로
//! - 자리는 `place` 하나로만 정해짐: 사용자가 고른 자리 → 처음 자리(first_top)
//! - 옛 파일은 읽기만. 여기를 쓸 수 없으면 옛 자리를 그대로 씀
use serde_json::{json, Map, Value};
use std::io::ErrorKind::NotFound;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const TOP: &str = "Nators-app";
pub const APP: &str = "FolioCraft";
pub const SET: &str = "설정.json";
pub const AI: &str = "AI 설정.json";
pub const CARTEA: &str = "Cartea";
/// 이 폴더에서는 아무것도 git에 올라가지 않음
const IGNORE: &str = "*\n!.gitignore\n";

/// 사용자가 고른 자리를 적는 파일 (LOCALAPPDATA\PAS). 없으면 처음 자리
const CHOSEN: &str = "저장자리.json";

/// 쓸 수 있으면 `at`, 아니면 까닭. `moved` = 사용자가 고른 자리
#[derive(Clone, Debug, Default)]
pub struct Place { pub at: Option<PathBuf>, pub want: Option<PathBuf>, pub why: String, pub moved: bool }

/// 처음 자리: 내 문서\Nators-app. 처음 값을 바꾸려면 여기 한 곳만 고침
fn first_top() -> Option<PathBuf> { crate::winsys::documents().filter(|d| d.is_absolute() && d.is_dir()).map(|d| d.join(TOP)) }
fn chosen() -> Option<PathBuf> { read(&crate::web::pas_home().join(CHOSEN)).ok().flatten().and_then(|v| v["Nators-app"].as_str().map(PathBuf::from)).filter(|p| p.is_absolute()) }
/// 폴더를 만들고 써 봄. .gitignore 는 없을 때만
pub fn prepare(top: Option<PathBuf>) -> Place {
    let Some(top) = top else { return Place { why: "윈도우의 「문서」 폴더를 찾지 못했습니다.".into(), ..Default::default() } };
    let at = top.join(APP);
    // 뽑아 둔 드라이브의 자리를 새로 만들지 않음
    if !top.parent().map(|p| p.is_dir()).unwrap_or(false) { return Place { why: "그 폴더가 지금 없습니다.".into(), want: Some(at), ..Default::default() }; }
    let go = || -> std::io::Result<()> {
        std::fs::create_dir_all(at.join(CARTEA))?;
        match std::fs::OpenOptions::new().write(true).create_new(true).open(at.join(".gitignore")) {
            Ok(mut f) => std::io::Write::write_all(&mut f, IGNORE.as_bytes())?,
            Err(_) if at.join(".gitignore").exists() => {}
            Err(e) => return Err(e),
        }
        let t = at.join(format!(".쓰기확인_{}", std::process::id()));
        std::fs::write(&t, "")?;
        std::fs::remove_file(&t)
    };
    match go() {
        Ok(()) => Place { at: Some(at.clone()), want: Some(at), ..Default::default() },
        Err(e) => Place { why: format!("이 폴더에 쓸 수 없습니다. {}", crate::fsname::why(&e, &at)), want: Some(at), ..Default::default() },
    }
}
/// 지금 자리. 켜 있는 동안은 한 자리이고, 고른 자리가 바뀔 때만 다시 봄 (따로 켜진 AI 도구도 따라옴)
pub fn place() -> Place {
    static P: Mutex<Option<(Option<PathBuf>, Place)>> = Mutex::new(None);
    if cfg!(test) { return Place::default(); }
    let c = chosen();
    let mut p = P.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((k, v)) = p.as_ref() { if *k == c { return v.clone(); } }
    let v = Place { moved: c.is_some(), ..prepare(c.clone().or_else(first_top)) };
    *p = Some((c, v.clone()));
    v
}
/// 고른 폴더 → Nators-app 폴더. Nators-app 이나 그 안의 FolioCraft 를 골라도 됨
fn top_of(d: &Path) -> PathBuf {
    let is = |p: &Path, n: &str| p.file_name().map(|x| x.to_string_lossy().eq_ignore_ascii_case(n)).unwrap_or(false);
    if is(d, TOP) { return d.to_path_buf(); }
    match d.parent() { Some(p) if is(d, APP) && is(p, TOP) => p.to_path_buf(), _ => d.join(TOP) }
}
fn plain(p: &Path) -> PathBuf { PathBuf::from(p.to_string_lossy().trim_start_matches(r"\\?\").to_string()) }
/// 새 자리에 없는 것만 복사. 돌려줌 = 새 자리에 이미 다른 것이 있어 그대로 둔 파일
fn copy(from: &Path, to: &Path) -> std::io::Result<Vec<String>> {
    let mut kept = vec![];
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?; let (t, n) = (e.file_type()?, e.file_name().to_string_lossy().to_string());
        let (a, b) = (e.path(), to.join(e.file_name()));
        if t.is_dir() { kept.extend(copy(&a, &b)?.into_iter().map(|x| format!("{}/{}", n, x))); continue; }
        if !t.is_file() || n == ".잠금" || n == ".gitignore" || n.ends_with(".쓰는중") || n.starts_with(".쓰기확인_") { continue; }
        let data = std::fs::read(&a)?;
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&b) {
            Ok(mut f) => { if let Err(e) = std::io::Write::write_all(&mut f, &data) { drop(f); let _ = std::fs::remove_file(&b); return Err(e); } }
            Err(_) if b.is_file() => { if std::fs::read(&b)? != data { kept.push(n); } }
            Err(e) => return Err(e),
        }
    }
    Ok(kept)
}
/// 「폴더 바꾸기」: 새 자리에 복사하고 그 자리를 씀. 옛 폴더는 그대로. `to` None = 처음 자리로
pub fn change(to: Option<&Path>, home: &Path) -> Result<(PathBuf, Vec<String>), String> { change_in(place().at, to.map(|d| top_of(&plain(d))).map(Ok).unwrap_or_else(|| first_top().ok_or("윈도우의 「문서」 폴더를 찾지 못했습니다.".to_string()))?, to.is_some(), home) }
fn change_in(now: Option<PathBuf>, top: PathBuf, keep: bool, home: &Path) -> Result<(PathBuf, Vec<String>), String> {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    if let (Some(n), Some(d)) = (&now, top.parent()) { if real(d).starts_with(real(n)) { return Err("지금 쓰는 폴더 안으로는 옮길 수 없습니다. 다른 폴더를 골라 주세요.".into()); } }
    let p = prepare(Some(top.clone()));
    let at = p.at.ok_or(p.why)?;
    let _l = guard()?;
    let kept = match &now { Some(n) if real(n) != real(&at) => copy(n, &at).map_err(|e| format!("새 자리에 복사하지 못해 전 자리를 그대로 씁니다. {}", crate::fsname::why(&e, &at)))?, _ => vec![] };
    let f = home.join(CHOSEN);
    if keep {
        std::fs::create_dir_all(home).map_err(|e| crate::fsname::why(&e, home))?;
        crate::inst::write_atomic(&f, json!({"Nators-app": top.to_string_lossy()}).to_string().as_bytes()).map_err(|e| crate::fsname::why(&e, &f))?;
    } else if f.exists() { std::fs::remove_file(&f).map_err(|e| crate::fsname::why(&e, &f))?; }
    Ok((at, kept))
}
pub fn file(name: &str) -> Option<PathBuf> { place().at.map(|d| d.join(name)) }
/// 모든 문서에 두루 쓰는 기억의 폴더
pub fn cartea() -> Option<PathBuf> { file(CARTEA) }

// ───────────────────────── 잠금 ─────────────────────────
/// 다른 프로그램(다른 창 · AI 도구 · 웹)과 겹치지 않게 잠깐 잠금. 10초 넘은 잠금은 남은 것으로 보고 치움
pub struct Lock(PathBuf);
impl Lock {
    pub fn at(p: PathBuf) -> Result<Lock, String> {
        let t = Instant::now();
        loop {
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
                Ok(_) => return Ok(Lock(p)),
                Err(_) if t.elapsed() < Duration::from_secs(3) => {
                    if std::fs::metadata(&p).ok().and_then(|m| m.modified().ok()).and_then(|m| m.elapsed().ok()).map(|a| a > Duration::from_secs(10)).unwrap_or(false) { let _ = std::fs::remove_file(&p); }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(format!("다른 곳에서 고치는 중입니다. 잠시 뒤 다시 해 주세요 ({})", e)),
            }
        }
    }
}
impl Drop for Lock { fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); } }

// ───────────────────────── 읽고 쓰기 ─────────────────────────
fn parse(b: &[u8]) -> Option<Value> { serde_json::from_slice::<Value>(b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(b)).ok().filter(|v| v.is_object()) }
/// 없으면 Ok(None), 있는데 못 읽으면 까닭
pub fn read(p: &Path) -> Result<Option<Value>, String> { bytes(p)?.map(|b| parse(&b).ok_or_else(|| broken(p))).transpose() }
fn bytes(p: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(p) { Ok(b) => Ok(Some(b)), Err(e) if e.kind() == NotFound => Ok(None), Err(e) => Err(format!("{}: 읽지 못했습니다 ({})", p.display(), e)) }
}
fn broken(p: &Path) -> String { format!("{}: 내용이 깨져 있어 덮어쓰지 않았습니다. 파일을 고치거나 다른 곳으로 옮겨 주세요", p.display()) }
/// `was` → `now` 에서 바뀐 칸만 `on` 에 옮김. 나머지(다른 창 · 웹이 적은 것, 모르는 칸)는 그대로
pub fn carry(was: &Value, now: &Value, on: &mut Value) {
    let (Some(a), Some(b)) = (was.as_object(), now.as_object()) else { if was != now { *on = now.clone(); } return };
    if !on.is_object() { *on = Value::Object(Map::new()); }
    let Some(o) = on.as_object_mut() else { return };
    let empty = json!({});
    for k in a.keys() { if !b.contains_key(k) { o.shift_remove(k); } }
    for (k, v) in b {
        let w = a.get(k).unwrap_or(&Value::Null);
        if w == v { continue; }
        if v.is_object() { carry(if w.is_object() { w } else { &empty }, v, o.entry(k.clone()).or_insert(Value::Null)); } else { o.insert(k.clone(), v.clone()); }
    }
}
/// 설정을 고치거나 자리를 바꾸는 동안 하나씩 (이 프로그램 안 · 다른 창)
fn guard() -> Result<(Lock, std::sync::MutexGuard<'static, ()>), String> {
    static ONE: Mutex<()> = Mutex::new(());
    let g = ONE.lock().unwrap_or_else(|e| e.into_inner());
    Ok((Lock::at(std::env::temp_dir().join("pas_설정.잠금"))?, g))
}
/// 파일(없으면 `first`)을 읽어 고치고 씀. 그 사이 누가 바꿨으면 바뀐 것을 다시 읽어 그 위에 고침
pub fn update(p: &Path, first: impl Fn() -> Value, mut edit: impl FnMut(&mut Value)) -> Result<Value, String> {
    let _l = guard()?;
    for i in 0..8 {
        if i > 0 { std::thread::sleep(Duration::from_millis(40)); }
        let old = bytes(p)?;
        let mut v = match &old { Some(b) => parse(b).ok_or_else(|| broken(p))?, None => first() };
        if !v.is_object() { v = json!({}); }
        let was = v.clone();
        edit(&mut v);
        if v["버전"].is_null() { v["버전"] = json!(1); }
        if old.is_some() && v == was { return Ok(v); }
        if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(|e| crate::fsname::why(&e, d))?; }
        if bytes(p)? != old { continue; }
        crate::inst::write_atomic(p, serde_json::to_string_pretty(&v).unwrap_or_default().as_bytes()).map_err(|e| crate::fsname::why(&e, p))?;
        return Ok(v);
    }
    Err(format!("{}: 다른 곳에서 계속 고치고 있어 저장하지 못했습니다. 잠시 뒤 다시 해 주세요", p.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("pas_nat_{}_{}", n, std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    #[test]
    fn makes_folder_once_and_keeps_gitignore() {
        let d = tmp("자리");
        let p = prepare(Some(d.join(TOP))); let at = p.at.unwrap();
        assert_eq!(at, d.join("Nators-app").join("FolioCraft")); assert!(at.join("Cartea").is_dir());
        assert_eq!(std::fs::read_to_string(at.join(".gitignore")).unwrap(), "*\n!.gitignore\n");
        std::fs::write(at.join(".gitignore"), "내 것").unwrap();
        assert!(prepare(Some(d.join(TOP))).at.is_some()); assert_eq!(std::fs::read_to_string(at.join(".gitignore")).unwrap(), "내 것");
        assert_eq!(std::fs::read_dir(&at).unwrap().count(), 2, "써 본 파일은 남지 않음");
        // 못 찾음 · 못 씀
        let p = prepare(None); assert!(p.at.is_none() && !p.why.is_empty());
        let e = tmp("막힘"); std::fs::write(e.join("Nators-app"), "파일").unwrap();
        let p = prepare(Some(e.join(TOP))); assert!(p.at.is_none() && p.want.is_some() && !p.why.is_empty()); assert_eq!(std::fs::read_to_string(e.join("Nators-app")).unwrap(), "파일");
        for x in [d, e] { let _ = std::fs::remove_dir_all(x); }
    }
    #[test]
    fn moves_by_copy_and_never_overwrites() {
        let d = tmp("옮김"); let home = d.join("home"); let (a, b) = (d.join("가"), d.join("나")); for x in [&a, &b] { std::fs::create_dir_all(x).unwrap(); }
        assert_eq!((top_of(&b), top_of(&b.join(TOP)), top_of(&b.join(TOP).join(APP))), (b.join(TOP), b.join(TOP), b.join(TOP)));
        let old = prepare(Some(a.join(TOP))).at.unwrap(); std::fs::write(old.join(SET), "설정").unwrap(); std::fs::write(old.join("Cartea/공통.md"), "기억").unwrap(); std::fs::write(old.join("Cartea/.잠금"), "").unwrap();
        let (at, kept) = change_in(Some(old.clone()), b.join(TOP), true, &home).unwrap();
        assert_eq!((std::fs::read_to_string(at.join(SET)).unwrap().as_str(), std::fs::read_to_string(at.join("Cartea/공통.md")).unwrap().as_str(), kept.len()), ("설정", "기억", 0)); assert!(!at.join("Cartea/.잠금").exists() && old.join(SET).is_file(), "옛 폴더는 그대로");
        assert_eq!(read(&home.join(CHOSEN)).unwrap().unwrap()["Nators-app"], json!(b.join(TOP).to_string_lossy()));
        // 되돌아가면 거기 있던 것을 덮지 않고 알림
        std::fs::write(at.join(SET), "새 설정").unwrap();
        let (_, kept) = change_in(Some(at.clone()), a.join(TOP), false, &home).unwrap(); assert_eq!(kept, [SET]); assert_eq!(std::fs::read_to_string(old.join(SET)).unwrap(), "설정"); assert!(!home.join(CHOSEN).exists());
        // 지금 폴더 안 · 없는 드라이브로는 안 바뀜
        assert!(change_in(Some(old.clone()), old.join("Cartea").join(TOP), true, &home).is_err() && change_in(Some(old), d.join("없음").join(TOP), true, &home).is_err() && !home.join(CHOSEN).exists() && !d.join("없음").exists());
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn carries_only_changes() {
        let (was, now) = (json!({"a": 1, "b": {"x": 1, "y": 2}, "c": 3}), json!({"a": 1, "b": {"x": 9}, "d": {"n": {"m": 1}}}));
        let mut on = json!({"a": 7, "b": {"x": 1, "y": 2, "웹": 5}, "c": 3, "모름": [1]});
        carry(&was, &now, &mut on);
        assert_eq!(on, json!({"a": 7, "b": {"x": 9, "웹": 5}, "d": {"n": {"m": 1}}, "모름": [1]}));
        let mut on = json!({}); carry(&json!({"d": {}}), &json!({"d": {"k": {}}, "e": {}}), &mut on); assert_eq!(on, json!({"d": {"k": {}}, "e": {}}));
    }
    #[test]
    fn writes_from_many_places_and_leaves_broken() {
        let d = tmp("함께"); let p = d.join("안").join(SET);
        std::thread::scope(|s| for t in 0..6 { let p = &p; s.spawn(move || for i in 0..10 { update(p, || json!({"처음": true}), |v| v[format!("{}_{}", t, i)] = json!(1)).unwrap(); }); });
        let v = read(&p).unwrap().unwrap(); assert_eq!(v.as_object().unwrap().len(), 62, "60개 모두 + 처음 + 버전");
        // 우리가 읽고 쓰는 사이 웹이 고침 → 둘 다 남음
        let mut n = 0;
        update(&p, || json!({}), |v| { n += 1; if n == 1 { let mut w = v.clone(); w["웹"] = json!("새것"); std::fs::write(&p, w.to_string()).unwrap(); } v["나"] = json!(2); }).unwrap();
        let v = read(&p).unwrap().unwrap(); assert_eq!((n, &v["웹"], &v["나"]), (2, &json!("새것"), &json!(2)));
        std::fs::write(&p, "{깨짐").unwrap(); assert!(update(&p, || json!({}), |v| v["a"] = json!(1)).is_err() && read(&p).is_err()); assert_eq!(std::fs::read_to_string(&p).unwrap(), "{깨짐");
        let _ = std::fs::remove_dir_all(d);
    }
}
