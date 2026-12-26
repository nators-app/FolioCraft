//! 글꼴 목록 — 글꼴 파일(ttf · otf · ttc)의 이름표(name 표)를 직접 읽는다. 바깥 프로그램 없음.
//! 윈도우: C:\Windows\Fonts · %LOCALAPPDATA%\Microsoft\Windows\Fonts. 다른 PC(시험): /usr/share/fonts 등, 없으면 fc-list.
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

fn env_dir(k: &str) -> Option<PathBuf> { std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from) }
fn home() -> PathBuf { env_dir("USERPROFILE").or_else(|| env_dir("HOME")).unwrap_or_else(|| PathBuf::from(".")) }

fn u16be(b: &[u8], i: usize) -> Option<u16> { Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?])) }
fn u32be(b: &[u8], i: usize) -> Option<u32> { Some(u32::from_be_bytes([*b.get(i)?, *b.get(i + 1)?, *b.get(i + 2)?, *b.get(i + 3)?])) }

/// 파일의 한 도막 (글꼴은 수십 MB라 통째로 읽지 않음)
fn part(f: &mut File, at: u64, len: usize) -> Option<Vec<u8>> {
    if len > 4 << 20 { return None; }
    f.seek(SeekFrom::Start(at)).ok()?;
    let mut b = vec![0; len];
    f.read_exact(&mut b).ok()?;
    Some(b)
}
/// 글꼴 하나(오프셋 off)의 이름표(name 표)
fn name_tab(f: &mut File, off: u64) -> Option<Vec<u8>> {
    let n = u16be(&part(f, off, 12)?, 4)? as usize;
    let d = part(f, off + 12, n * 16)?;
    let r = (0..n).map(|i| i * 16).find(|r| d.get(*r..*r + 4) == Some(b"name"))?;
    part(f, u32be(&d, r + 8)? as u64, u32be(&d, r + 12)? as usize)
}
/// 이름표 → (한국어 이름, 영어 이름)
fn names_at(b: &[u8]) -> Option<(Option<String>, Option<String>)> {
    let t = 0;
    let count = u16be(b, t + 2)? as usize;
    let so = t + u16be(b, t + 4)? as usize;
    // (점수, 글) — 16(묶음 이름)이 1보다 우선
    let mut ko: Option<(u8, String)> = None;
    let mut en: Option<(u8, String)> = None;
    for i in 0..count {
        let r = t + 6 + i * 12;
        let (pid, eid, lid, nid, len, o) = (u16be(b, r)?, u16be(b, r + 2)?, u16be(b, r + 4)?, u16be(b, r + 6)?, u16be(b, r + 8)? as usize, u16be(b, r + 10)? as usize);
        if nid != 1 && nid != 16 { continue; }
        let raw = b.get(so + o..so + o + len)?;
        let s = if pid == 3 || pid == 0 { let w: Vec<u16> = raw.chunks(2).filter(|c| c.len() == 2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect(); String::from_utf16_lossy(&w) }
            else if pid == 1 && eid == 0 { raw.iter().map(|c| *c as char).collect() } else { continue };
        let s = s.trim().to_string();
        if s.is_empty() { continue; }
        let score = if nid == 16 { 2 } else { 1 };
        let is_ko = pid == 3 && lid == 0x0412;
        let is_en = (pid == 3 && lid == 0x0409) || pid == 1 || pid == 0;
        if is_ko && ko.as_ref().map(|x| x.0 < score).unwrap_or(true) { ko = Some((score, s.clone())); }
        if is_en && en.as_ref().map(|x| x.0 < score).unwrap_or(true) { en = Some((score, s)); }
    }
    Some((ko.map(|x| x.1), en.map(|x| x.1)))
}

/// 글꼴 파일 → 그 안의 글꼴들 (한국어 이름, 영어 이름)
pub fn read_names(path: &Path) -> Vec<(Option<String>, Option<String>)> {
    let Ok(mut f) = File::open(path) else { return vec![] };
    let mut out = vec![];
    let Some(h) = part(&mut f, 0, 12) else { return out };
    let at: Vec<u64> = if h.starts_with(b"ttcf") {
        let n = u32be(&h, 8).unwrap_or(0).min(64) as usize;
        part(&mut f, 12, n * 4).map(|t| (0..n).filter_map(|i| u32be(&t, i * 4)).map(u64::from).collect()).unwrap_or_default()
    } else { vec![0] };
    for o in at { if let Some(x) = name_tab(&mut f, o).and_then(|b| names_at(&b)) { out.push(x); } }
    out
}

fn font_dirs() -> Vec<PathBuf> {
    let mut v = vec![];
    if cfg!(windows) {
        let win = env_dir("WINDIR").or_else(|| env_dir("SystemRoot")).unwrap_or(PathBuf::from("C:\\Windows"));
        v.push(win.join("Fonts"));
        v.push(env_dir("LOCALAPPDATA").unwrap_or_else(|| home().join(".local").join("share")).join("Microsoft").join("Windows").join("Fonts"));
    } else {
        for d in ["/usr/share/fonts", "/usr/local/share/fonts", "/Library/Fonts", "/System/Library/Fonts"] { v.push(PathBuf::from(d)); }
        v.push(home().join(".local/share/fonts"));
        v.push(home().join(".fonts"));
        v.push(home().join("Library/Fonts"));
    }
    v
}
fn walk(d: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    let Ok(rd) = std::fs::read_dir(d) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() { if depth < 4 { walk(&p, out, depth + 1); } continue; }
        let l = p.to_string_lossy().to_lowercase();
        if l.ends_with(".ttf") || l.ends_with(".otf") || l.ends_with(".ttc") || l.ends_with(".otc") { out.push(p); }
    }
}

/// 설치된 글꼴: [{"이름","영문","파일"}] 이름 차례
pub fn list() -> Value {
    let mut files = vec![];
    for d in font_dirs() { walk(&d, &mut files, 0); }
    let mut m: BTreeMap<String, Value> = BTreeMap::new();
    for f in &files {
        for (ko, en) in read_names(f) {
            let Some(name) = ko.clone().or(en.clone()) else { continue };
            m.entry(name.clone()).or_insert_with(|| json!({"이름": name, "영문": en.unwrap_or_default(), "파일": f.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()}));
        }
    }
    if m.is_empty() && !cfg!(windows) {
        if let Ok(o) = std::process::Command::new("fc-list").arg(":").arg("family").output() {
            for line in String::from_utf8_lossy(&o.stdout).lines() {
                for n in line.split(',') { let n = n.trim(); if !n.is_empty() { m.entry(n.to_string()).or_insert(json!({"이름": n, "영문": n, "파일": ""})); } }
            }
        }
    }
    Value::Array(m.into_values().collect())
}
