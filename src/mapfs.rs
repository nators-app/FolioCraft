//! v2.6.28 데이터 지도 · 프로젝트 기억의 파일 일 — 화면(web)과 AI 도구(MCP)가 같이 씀
//! - 그림 · 자료소스 · 도장기록은 읽기만. 쓰는 곳은 문서 폴더 「기억\」 과 두루 쓰는 Cartea 폴더(natdir) 두 곳
//! - AI에게 나가는 글은 `mask` 를 거침 (전화 · 메일 · 주민번호 · 사용자 폴더 · 열쇠 · 인적사항)
//! - 낱말 찾기: 안에 든 Cartea 찾기 엔진(cartea/)을 씀. 이 PC에 같거나 새 cartea-find 가 있으면 그쪽, 찾은 것이 없으면 자체 찾기
use md5::{Digest, Md5};
use pas_core::{dmap, memo};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, UNIX_EPOCH};
use crate::natdir::Lock;

const EXT: [&str; 6] = ["jpg", "jpeg", "png", "webp", "bmp", "tif"];
const FILES_MAX: usize = 3000;
const BYTES_MAX: u64 = 80 * 1024 * 1024;

type Key = (PathBuf, u64, u128);
static CACHE: Mutex<Option<HashMap<Key, Option<dmap::Pic>>>> = Mutex::new(None);
static BOOK: Mutex<()> = Mutex::new(());

fn is_pic(p: &Path) -> bool { p.extension().map(|e| { let e = e.to_string_lossy().to_lowercase(); e == "tiff" || EXT.contains(&e.as_str()) }).unwrap_or(false) }
fn key_of(p: &Path) -> Option<Key> {
    let m = std::fs::metadata(p).ok().filter(|m| m.is_file())?;
    let t = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
    Some((p.to_path_buf(), m.len(), t))
}
fn measure(p: &Path) -> Option<dmap::Pic> {
    let b = std::fs::read(p).ok()?;
    let md5: String = Md5::digest(&b).iter().map(|x| format!("{:02x}", x)).collect();
    drop(b);
    let im = crate::sian_build::open_oriented(p).ok()?;
    let g = im.resize_exact(17, 16, image::imageops::FilterType::Triangle).to_luma8();
    let mut dh = [0u64; 4];
    let (mut lo, mut hi) = (255u8, 0u8);
    for y in 0..16u32 {
        for x in 0..16u32 {
            let (a, c) = (g.get_pixel(x, y).0[0], g.get_pixel(x + 1, y).0[0]);
            lo = lo.min(a); hi = hi.max(a);
            if a > c { let i = (y * 16 + x) as usize; dh[i / 64] |= 1 << (i % 64); }
        }
    }
    let col = im.resize_exact(8, 8, image::imageops::FilterType::Triangle).to_rgb8().into_raw();
    Some(dmap::Pic { w: im.width(), h: im.height(), md5, dh, col, flat: hi.saturating_sub(lo) < 40, ..Default::default() })
}
/// 여러 파일을 한꺼번에 (바뀌지 않은 파일은 다시 안 읽음)
pub(crate) fn measure_all(list: &[PathBuf]) -> Vec<Option<dmap::Pic>> {
    let keys: Vec<Option<Key>> = list.iter().map(|p| key_of(p).filter(|k| k.1 <= BYTES_MAX)).collect();
    let have: HashMap<Key, Option<dmap::Pic>> = CACHE.lock().ok().map(|c| keys.iter().flatten().filter_map(|k| c.as_ref()?.get(k).map(|v| (k.clone(), v.clone()))).collect()).unwrap_or_default();
    let todo: Vec<&Key> = keys.iter().flatten().filter(|k| !have.contains_key(*k)).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done: Mutex<HashMap<Key, Option<dmap::Pic>>> = Mutex::new(HashMap::new());
    let n = std::thread::available_parallelism().map(|x| x.get()).unwrap_or(2).min(4);
    std::thread::scope(|s| {
        for _ in 0..n {
            s.spawn(|| loop {
                let Some(k) = todo.get(next.fetch_add(1, std::sync::atomic::Ordering::SeqCst)) else { break };
                let v = measure(&k.0);
                if let Ok(mut d) = done.lock() { d.insert((*k).clone(), v); }
            });
        }
    });
    let done = done.into_inner().unwrap_or_default();
    if let Ok(mut c) = CACHE.lock() { c.get_or_insert_with(HashMap::new).extend(done.clone()); }
    keys.iter().map(|k| k.as_ref().and_then(|k| have.get(k).or_else(|| done.get(k)).cloned().flatten())).collect()
}
pub(crate) fn walk(dir: &Path, depth: usize, pics: &mut Vec<PathBuf>, others: &mut usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut l: Vec<_> = rd.flatten().collect();
    l.sort_by_key(|e| e.file_name());
    for e in l {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.starts_with("~$") || name.eq_ignore_ascii_case("desktop.ini") || name.eq_ignore_ascii_case("thumbs.db") { continue; }
        let Ok(t) = e.file_type() else { continue }; // 바로 가기는 따라가지 않음
        if t.is_dir() { if depth < 8 { walk(&e.path(), depth + 1, pics, others); } }
        else if t.is_file() { if is_pic(&e.path()) && pics.len() < FILES_MAX { pics.push(e.path()); } else { *others += 1; } }
    }
}
pub(crate) fn rel(base: &Path, p: &Path) -> String { p.strip_prefix(base).unwrap_or(p).components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join("/") }
/// 원본 폴더 이름 「02-견본 …」 → 「02」
fn origin_project(r: &str) -> String {
    let d: String = r.chars().take_while(|c| c.is_ascii_digit()).collect();
    if r.contains('/') && !d.is_empty() && d.len() <= 3 { d } else { String::new() }
}

pub(crate) fn baked(doc: &Value, src: &Path, dir: &Path) -> Result<Value, String> { crate::sian_build::bake_pas(doc.clone(), src, dir).map(|x| x.0) }

/// 데이터 지도. `dir` = 문서 폴더, `src` = 자료소스 (없어도 됨)
pub fn map(doc: &Value, dir: &Path, src: Option<&Path>) -> Result<Value, String> {
    let none = dir.join("\u{0}없음");
    let src = src.unwrap_or(&none);
    let plan = baked(doc, src, dir)?;
    let gmap = &doc["그림"];
    let slots = dmap::slots(&plan);
    // 자리마다 파일 길 (문서에 적힌 길이 밖을 가리키면 읽지 않음)
    let at: Vec<Option<PathBuf>> = slots.iter().map(|s| {
        let f = gmap[&s.file].as_str().unwrap_or(&s.file);
        let bases: [&Path; 2] = if s.added { [dir, src] } else { [src, dir] };
        bases.iter().filter_map(|b| crate::web::safe_join(b, f)).find(|p| p.is_file())
    }).collect();
    let (mut list, mut others): (Vec<(PathBuf, String, bool)>, usize) = (vec![], 0);
    let mut seen = std::collections::HashSet::new();
    for sub in ["그림", "추가그림"] {
        let (mut v, mut o) = (vec![], 0);
        walk(&dir.join(sub), 0, &mut v, &mut o);
        for p in v { if seen.insert(p.clone()) { list.push((p.clone(), rel(dir, &p), false)); } }
    }
    let mut v = vec![];
    walk(src, 0, &mut v, &mut others);
    for p in v { if seen.insert(p.clone()) { list.push((p.clone(), rel(src, &p), true)); } }
    for p in at.iter().flatten() { if seen.insert(p.clone()) { list.push((p.clone(), if p.starts_with(src) { rel(src, p) } else { rel(dir, p) }, p.starts_with(src))); } }
    let paths: Vec<PathBuf> = list.iter().map(|x| x.0.clone()).collect();
    let (mut pics, mut index) = (vec![], HashMap::new());
    for ((p, name, origin), m) in list.into_iter().zip(measure_all(&paths)) {
        let Some(mut m) = m else { continue };
        m.project = if origin { origin_project(&name) } else { String::new() };
        m.file = name;
        m.origin = origin;
        index.insert(p, pics.len());
        pics.push(m);
    }
    let found: Vec<Option<usize>> = at.iter().map(|p| p.as_ref().and_then(|p| index.get(p).copied())).collect();
    let mut m = dmap::build(&plan, &slots, &found, &pics);
    m["other_files"] = json!(others);
    Ok(m)
}

// ───────────────────────── 도장 기록 ─────────────────────────
/// 지난 도장 (파일) + 지금 문서의 답 달린 도장. 새것부터
pub fn stamps(doc: &Value, dir: &Path) -> Vec<Value> {
    let mut l: Vec<Value> = vec![];
    let log = dir.join(pas_core::stamp::LOG_DIR);
    for f in std::fs::read_dir(&log).into_iter().flatten().flatten().map(|e| e.path()).filter(|f| f.extension().map(|x| x == "json").unwrap_or(false)) {
        let v: Value = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()).unwrap_or(Value::Null);
        l.extend(v["기록"].as_array().cloned().unwrap_or_default());
    }
    l.extend(doc["편집"]["도장"].as_array().cloned().unwrap_or_default());
    l.sort_by(|a, b| b["처리한때"].as_str().unwrap_or("").cmp(a["처리한때"].as_str().unwrap_or("")));
    l
}
fn stamp_project(plan_pages: &[Value], s: &Value) -> String {
    s["쪽"].as_u64().and_then(|p| plan_pages.get(p as usize)).and_then(|p| p["project"].as_str()).unwrap_or("공통").to_string()
}
/// 도장 답 (기억 창 · recall) — 답이 달린 것만
pub fn stamp_answers(doc: &Value, dir: &Path, project: &str) -> Vec<Value> {
    let pages = dmap::pages(&doc["배치표"]);
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    stamps(doc, dir).iter().filter(|s| !text(&s["답"]).is_empty()).filter_map(|s| {
        let p = stamp_project(&pages, s);
        (project.is_empty() || p == project).then(|| json!({"project": p, "page": s["쪽"].as_u64().map(|x| x + 1), "tag": text(&s["칸이름"]), "memo": text(&s["메모"]), "answer": text(&s["답"]), "when": text(&s["처리한때"])}))
    }).take(60).collect()
}

// ───────────────────────── 기억 ─────────────────────────
// 두 자리: 문서 옆 「기억\」(프로젝트마다 · AI 제안)과 내 문서\Nators-app\FolioCraft\Cartea\(공통 = 모든 문서에 두루 씀)
// 새 「공통」은 Cartea 에. 앞서 적은 것은 있던 자리에 두고 읽음. Cartea 를 쓸 수 없으면 모두 문서 옆에
fn near(dir: &Path) -> PathBuf { dir.join(memo::DIR) }
/// 이 프로젝트의 새 기억을 둘 폴더
fn home_of(dir: &Path, far: Option<&Path>, project: &str) -> PathBuf { match far { Some(f) if project == "공통" => f.to_path_buf(), _ => near(dir) } }
fn homes(dir: &Path, far: Option<&Path>) -> Vec<PathBuf> { std::iter::once(near(dir)).chain(far.map(|f| f.to_path_buf())).collect() }
fn book_names(home: &Path) -> Vec<String> {
    let mut l: Vec<String> = std::fs::read_dir(home).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n == "공통.md" || (n.starts_with("프로젝트_") && n.ends_with(".md"))).collect();
    l.sort();
    l
}
fn load(path: &Path) -> Result<(String, Vec<String>), String> {
    match std::fs::read(path) {
        Ok(b) => String::from_utf8(b).map(|t| memo::split(&t)).map_err(|_| format!("{}: 글자 형식(UTF-8)이 아니라 고치지 않았습니다", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((String::new(), vec![])),
        Err(e) => Err(format!("{}: 읽지 못했습니다 ({})", path.display(), e)),
    }
}
fn store(path: &Path, head: &str, items: &[String]) -> Result<(), String> {
    if let Some(d) = path.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    crate::inst::write_atomic(path, memo::join(head, items).as_bytes()).map_err(|e| format!("{}: 쓰지 못했습니다 ({})", path.display(), e))
}
/// 손으로 적어 번호가 없는 항목은 글에서 번호를 만듦
fn id_of(block: &str) -> String {
    let e = memo::read(block);
    if !e.id.is_empty() { return e.id; }
    format!("h{}", Md5::digest(block.trim().as_bytes()).iter().take(6).map(|x| format!("{:02x}", x)).collect::<String>())
}
fn view(block: &str, file: &str) -> Value {
    let mut e = memo::read(block);
    e.id = id_of(block);
    if e.project.is_empty() { e.project = file.strip_prefix("프로젝트_").and_then(|f| f.strip_suffix(".md")).unwrap_or("공통").to_string(); }
    memo::json_of(&e)
}
/// 화면 · AI가 함께 읽는 목록: {items, pending, folder, far}. 두루 쓰는 자리의 것은 "far": true
pub fn memory(dir: &Path) -> Value { memory_in(dir, crate::natdir::cartea().as_deref()) }
fn memory_in(dir: &Path, far: Option<&Path>) -> Value {
    let (mut items, mut pending) = (vec![], vec![]);
    for h in homes(dir, far) {
        let is_far = Some(h.as_path()) == far;
        let see = |b: &String, n: &str| { let mut v = view(b, n); if is_far { v["far"] = json!(true); } v };
        for n in book_names(&h) { if let Ok((_, l)) = load(&h.join(&n)) { items.extend(l.iter().map(|b| see(b, &n))); } }
        if let Ok((_, l)) = load(&h.join(memo::PENDING)) { pending.extend(l.iter().map(|b| see(b, memo::PENDING))); }
    }
    json!({"items": items, "pending": pending, "folder": near(dir).display().to_string(), "far": far.map(|f| f.display().to_string())})
}
/// 다른 프로그램(AI 도구 · 웹)과 겹치지 않게 폴더마다 「.잠금」
fn lock_at(home: &Path) -> Result<Lock, String> {
    std::fs::create_dir_all(home).map_err(|e| e.to_string())?;
    Lock::at(home.join(".잠금"))
}
fn new_id(taken: &[String]) -> String {
    let base = format!("m{}", chrono::Local::now().format("%Y%m%d-%H%M%S"));
    (1..).map(|i| if i == 1 { base.clone() } else { format!("{}-{}", base, i) }).find(|x| !taken.contains(x)).unwrap_or(base)
}
fn now() -> String { chrono::Local::now().format("%Y-%m-%d %H:%M").to_string() }
/// 열쇠처럼 보이는 글은 적지 않음 (두루 쓰는 자리는 OneDrive로 올라갈 수 있음)
fn no_keys(e: &mut memo::Entry) {
    static RE: std::sync::OnceLock<Option<regex::Regex>> = std::sync::OnceLock::new();
    if let Some(re) = RE.get_or_init(|| regex::Regex::new(&for_rust(KEYLIKE)).ok()) { for t in [&mut e.text, &mut e.title, &mut e.source] { *t = re.replace_all(t, "[가림]").into_owned(); } }
}
fn add(dir: &Path, far: Option<&Path>, home: &Path, name: &str, mut e: memo::Entry) -> Result<Value, String> {
    let path = home.join(name);
    let (mut head, mut items) = load(&path)?;
    if items.len() >= memo::ITEM_MAX { return Err(format!("{}: 기억이 {}개를 넘었습니다 — 안 쓰는 것을 지우고 다시", name, memo::ITEM_MAX)); }
    if head.is_empty() && items.is_empty() { head = format!("# {}\n\n", name.trim_end_matches(".md").replace('_', " ")); }
    // 번호는 두 자리를 통틀어 하나
    let all = memory_in(dir, far);
    let taken: Vec<String> = ["items", "pending"].iter().flat_map(|k| all[*k].as_array().into_iter().flatten()).filter_map(|x| x["id"].as_str()).map(|x| x.to_string()).collect();
    e.id = new_id(&taken);
    if e.when.is_empty() { e.when = now(); }
    if Some(home) == far { no_keys(&mut e); }
    items.push(memo::block(&e));
    store(&path, &head, &items)?;
    Ok(memo::json_of(&e))
}
fn take(path: &Path, id: &str) -> Result<String, String> {
    let (head, mut items) = load(path)?;
    let i = items.iter().position(|b| id_of(b) == id).ok_or("그 기억이 없습니다 — 창을 다시 열어 주세요")?;
    let b = items.remove(i);
    store(path, &head, &items)?;
    Ok(b)
}
fn has(path: &Path, id: &str) -> bool { load(path).map(|(_, l)| l.iter().any(|b| id_of(b) == id)).unwrap_or(false) }
/// (폴더, 파일 이름)
fn find_book(dir: &Path, far: Option<&Path>, id: &str) -> Option<(PathBuf, String)> {
    homes(dir, far).into_iter().flat_map(|h| book_names(&h).into_iter().map(move |n| (h.clone(), n))).find(|(h, n)| has(&h.join(n), id))
}
/// 화면에서 작가가 하는 일: add · edit · delete · accept · reject
pub fn memory_do(dir: &Path, v: &Value) -> Result<Value, String> { memory_do_in(dir, crate::natdir::cartea().as_deref(), v) }
fn memory_do_in(dir: &Path, far: Option<&Path>, v: &Value) -> Result<Value, String> {
    let op = v["op"].as_str().unwrap_or("");
    let id = v["id"].as_str().unwrap_or("");
    let _g = BOOK.lock().map_err(|_| "기억 잠금".to_string())?;
    let mut locks = vec![];
    for h in homes(dir, far) { locks.push(lock_at(&h)?); }
    match op {
        "add" => { let mut e = memo::clean(v)?; if e.who.is_empty() { e.who = "작가".into(); } add(dir, far, &home_of(dir, far, &e.project), &memo::file_of(&e.project), e) }
        "edit" => {
            let mut e = memo::clean(v)?;
            let (h, name) = find_book(dir, far, id).ok_or("그 기억이 없습니다 — 창을 다시 열어 주세요")?;
            let path = h.join(&name);
            let (head, mut items) = load(&path)?;
            let i = items.iter().position(|b| id_of(b) == id).ok_or("그 기억이 없습니다")?;
            let old = memo::read(&items[i]);
            e.id = id.to_string(); e.who = old.who; e.when = now();
            let new_name = memo::file_of(&e.project);
            // 프로젝트를 바꾸지 않았으면 있던 자리에서 고침
            let to_home = if new_name == name { h.clone() } else { home_of(dir, far, &e.project) };
            if Some(to_home.as_path()) == far { no_keys(&mut e); }
            if new_name == name { items[i] = memo::rewrite(&items[i], &e); store(&path, &head, &items)?; }
            else { // 새 자리에 먼저 쓰고 옛 자리에서 뺌
                let to = to_home.join(&new_name);
                let (h2, mut l2) = load(&to)?;
                l2.push(memo::rewrite(&items[i], &e));
                store(&to, &h2, &l2)?;
                items.remove(i);
                store(&path, &head, &items)?;
            }
            Ok(memo::json_of(&e))
        }
        "delete" => { let (h, name) = find_book(dir, far, id).ok_or("그 기억이 없습니다 — 창을 다시 열어 주세요")?; take(&h.join(name), id)?; Ok(json!({"ok": true})) }
        "accept" | "reject" => {
            let from = homes(dir, far).into_iter().map(|h| h.join(memo::PENDING)).find(|p| has(p, id)).ok_or("그 제안이 없습니다")?;
            if op == "reject" { take(&from, id)?; return Ok(json!({"ok": true})); }
            let (_, l) = load(&from)?;
            let b = l.iter().find(|b| id_of(b) == id).ok_or("그 제안이 없습니다")?;
            let e = memo::clean(&memo::json_of(&memo::read(b)))?;
            let r = add(dir, far, &home_of(dir, far, &e.project), &memo::file_of(&e.project), e)?;
            take(&from, id)?;
            Ok(r)
        }
        _ => Err("모르는 일".into()),
    }
}
/// AI가 남기자고 함 — 문서 옆 「후보.md」에만 (작가가 화면에서 「기억하기」를 눌러야 기억이 됨)
pub fn propose(dir: &Path, v: &Value, who: &str, doc: &Value) -> Result<Value, String> {
    let mut e = memo::clean(v)?;
    let extra = personal(doc);
    e.text = mask(&e.text, &extra); e.title = mask(&e.title, &extra); e.source = mask(&e.source, &extra);
    e.who = who.to_string(); e.when = String::new();
    let _g = BOOK.lock().map_err(|_| "기억 잠금".to_string())?;
    let _l = lock_at(&near(dir))?;
    add(dir, crate::natdir::cartea().as_deref(), &near(dir), memo::PENDING, e)
}

// ───────────────────────── 개인 값 가리기 ─────────────────────────
pub use pas_core::memops::personal;
use pas_core::memops::{for_rust, KEYLIKE};
pub fn mask(s: &str, extra: &[String]) -> String {
    static RE: std::sync::OnceLock<Option<regex::Regex>> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(&for_rust(pas_core::memops::SECRETS)).ok());
    let mut t = s.to_string();
    for x in extra { if t.contains(x.as_str()) { t = t.replace(x.as_str(), "[가림]"); } }
    match re { Some(re) => re.replace_all(&t, "[가림]").into_owned(), None => "[가림]".into() }
}
pub fn mask_all(v: &mut Value, extra: &[String]) { pas_core::memops::each(v, &|t| mask(t, extra)); }

// ───────────────────────── 찾기 ─────────────────────────
/// 칸 글 · 도장 · 기억을 한 목록으로
fn units(doc: &Value, dir: &Path, plan: &Value) -> Vec<dmap::Unit> {
    let mut u = dmap::cells(plan);
    let pages = dmap::pages(plan);
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    for x in stamps(doc, dir) {
        let text = [s(&x["메모"]), s(&x["답"])].join(" ");
        if text.trim().is_empty() { continue; }
        u.push(dmap::Unit { kind: "도장", page: x["쪽"].as_u64().map(|p| p as usize + 1).unwrap_or(0), tag: s(&x["칸이름"]), project: stamp_project(&pages, &x), text });
    }
    for m in memory(dir)["items"].as_array().into_iter().flatten() {
        u.push(dmap::Unit { kind: "기억", page: 0, tag: s(&m["title"]), project: s(&m["project"]), text: [s(&m["title"]), s(&m["text"]), s(&m["source"])].join(" ") });
    }
    u
}
fn cartea_exe() -> Option<PathBuf> {
    if let Some(v) = std::env::var_os("PAS_CARTEA_FIND") { let p = PathBuf::from(v); return p.is_file().then_some(p); }
    let name = if cfg!(windows) { "cartea-find.exe" } else { "cartea-find" };
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default().into_iter()
        .chain(home.map(|h| h.join(".cargo").join("bin"))).filter(|d| d.is_absolute()).map(|d| d.join(name)).find(|p| p.is_file())
}
/// cartea-find 에 글을 흘려 넣고 맞는 순서를 받음 (PC 안에서만 · 5초 넘으면 그만)
fn cartea_pc(exe: &Path, units: &[dmap::Unit], q: &str) -> Option<Vec<usize>> {
    let mut input = String::new();
    for (i, u) in units.iter().enumerate() { input += &json!({"name": format!("u{:05}.txt", i), "title": format!("{} {}", u.page, u.tag), "text": u.text}).to_string(); input.push('\n'); }
    let mut cmd = std::process::Command::new(exe);
    cmd.args(["--docs", "-", "--json", "--budget", "6000", "--"]).arg(q)
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000); } // 검은 창 없이
    let mut child = cmd.spawn().ok()?;
    let (mut i, mut o) = (child.stdin.take()?, child.stdout.take()?);
    let w = std::thread::spawn(move || { let _ = i.write_all(input.as_bytes()); });
    let r = std::thread::spawn(move || { let mut s = String::new(); let _ = (&mut o).take(4 << 20).read_to_string(&mut s); s });
    let t = Instant::now();
    let ok = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st.success(),
            Ok(None) if t.elapsed() < Duration::from_secs(5) => std::thread::sleep(Duration::from_millis(20)),
            _ => { let _ = child.kill(); let _ = child.wait(); return None; } // 자기가 띄운 것만 끔
        }
    };
    let _ = w.join();
    let out = r.join().ok()?;
    if !ok { return None; }
    let v: Value = serde_json::from_str(out.trim()).ok().filter(|v: &Value| v["contract"] == "cartea-find/adapter-1")?;
    if ver(v["version"].as_str().unwrap_or("")) < ver(::cartea::VERSION) { return None; } // 안에 든 것보다 옛 엔진은 쓰지 않음
    let mut l: Vec<usize> = vec![];
    for h in v["branches"].as_array()?.iter().flat_map(|b| b["hits"].as_array().into_iter().flatten()) {
        let n = h["name"].as_str().and_then(|n| n.strip_prefix('u')).and_then(|n| n.strip_suffix(".txt")).and_then(|n| n.parse::<usize>().ok());
        if let Some(n) = n.filter(|n| *n < units.len() && !l.contains(n)) { l.push(n); }
    }
    (!l.is_empty()).then_some(l)
}
fn ver(v: &str) -> [u32; 3] {
    let mut n = v.split('.').map(|x| x.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0));
    std::array::from_fn(|_| n.next().unwrap_or(0))
}
/// PC의 새 엔진 → 안에 든 엔진. 엔진이 넘어져도 자체 찾기로 이어 감
fn cartea(units: &[dmap::Unit], q: &str) -> Option<Vec<usize>> {
    if q.trim().is_empty() { return None; }
    if let Some(l) = cartea_exe().and_then(|e| cartea_pc(&e, units, q)) { return Some(l); }
    let docs: Vec<(String, String)> = units.iter().map(|u| (format!("{} {}", u.page, u.tag), u.text.clone())).collect();
    std::panic::catch_unwind(|| ::cartea::order(&docs, q, 5)).ok().filter(|l| !l.is_empty())
}
/// 낱말 찾기 → {hits, by}
pub fn search(doc: &Value, dir: &Path, src: Option<&Path>, q: &str, project: &str) -> Result<Value, String> {
    let q: String = q.chars().take(200).collect();
    let plan = baked(doc, src.unwrap_or(dir), dir)?;
    let mut u = units(doc, dir, &plan);
    if !project.is_empty() { u.retain(|x| x.project == project); }
    let own: Vec<&dmap::Unit> = dmap::search(&u, &q, 40);
    let (hits, by) = match cartea(&u, &q) {
        Some(order) => {
            let mut l: Vec<&dmap::Unit> = order.iter().filter_map(|i| u.get(*i)).collect();
            for x in &own { if !l.iter().any(|y| std::ptr::eq(*y, *x)) { l.push(x); } }
            l.truncate(40);
            (l, "cartea-find")
        }
        None => (own, "자체"),
    };
    let hits: Vec<Value> = hits.iter().map(|h| json!({"kind": h.kind, "page": h.page, "tag": h.tag, "project": h.project, "text": dmap::excerpt(&h.text, &q, 90)})).collect();
    Ok(json!({"hits": hits, "by": by}))
}

/// AI가 읽는 기억: 작가 결정 · 도장 답 · 사실 값 (pas mcp와 「AI와 대화」가 함께 씀). 나가기 전에 개인 값을 가림
pub fn recall(doc: &Value, dir: &Path, project: &str, query: &str) -> Value {
    let mut out = pas_core::memops::recall(doc, &memory(dir), stamp_answers(doc, dir, ""), project, query);
    mask_all(&mut out, &personal(doc));
    out
}

// ───────────────────────── 화면이 부르는 곳 ─────────────────────────
/// `/api/map` · `/api/mem` — 몸: {doc: 지금 화면의 문서, q?, project?, op? …}
pub fn api(path: &str, dir: &Path, src: &Path, body: &[u8]) -> Result<Value, String> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "보낸 글을 읽지 못했습니다".to_string())?;
    let doc = &v["doc"];
    let src = src.is_dir().then_some(src);
    if path == "/api/map" {
        return match v["q"].as_str().map(str::trim).filter(|q| !q.is_empty()) { Some(q) => search(doc, dir, src, q, ""), None => map(doc, dir, src) };
    }
    if v["op"] == "recall" {
        let p = v["project"].as_str().unwrap_or("").trim();
        if !p.is_empty() && !memo::project_ok(p) { return Err("project는 「공통」이나 번호(01 …)입니다".into()); }
        return Ok(recall(doc, dir, p, v["query"].as_str().unwrap_or("")));
    }
    if v["op"].as_str().is_some() { memory_do(dir, &v)?; }
    let mut m = memory(dir);
    m["stamps"] = json!(stamp_answers(doc, dir, ""));
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("pas_mapfs_{}_{}", n, std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    #[test]
    fn memory_add_edit_delete_and_proposal_needs_accept() {
        let d = tmp("mem");
        let a = memory_do(&d, &json!({"op": "add", "text": "표지는 흰 바탕", "project": "02"})).unwrap();
        let id = a["id"].as_str().unwrap().to_string();
        assert!(d.join("기억/프로젝트_02.md").is_file());
        memory_do(&d, &json!({"op": "edit", "id": id, "text": "표지는 검은 바탕", "project": "공통"})).unwrap();
        let m = memory(&d);
        assert_eq!(m["items"].as_array().unwrap().len(), 1);
        assert_eq!((m["items"][0]["project"].as_str(), m["items"][0]["text"].as_str()), (Some("공통"), Some("표지는 검은 바탕")));
        memory_do(&d, &json!({"op": "delete", "id": id})).unwrap();
        assert!(memory(&d)["items"].as_array().unwrap().is_empty());
        let doc = json!({"통합정보": {"인적사항": {"이름": "홍길동"}}});
        propose(&d, &json!({"text": "홍길동 010-1234-5678 로 연락", "project": "공통"}), "Claude", &doc).unwrap();
        let m = memory(&d);
        assert!(m["items"].as_array().unwrap().is_empty(), "AI가 적은 것은 기억이 아니라 제안");
        assert_eq!(m["pending"][0]["text"], "[가림] [가림] 로 연락");
        let pid = m["pending"][0]["id"].as_str().unwrap().to_string();
        memory_do(&d, &json!({"op": "accept", "id": pid})).unwrap();
        let m = memory(&d);
        assert_eq!((m["items"].as_array().unwrap().len(), m["pending"].as_array().unwrap().len()), (1, 0));
        assert!(!d.join("기억/.잠금").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn common_memory_lives_in_cartea() {
        let d = tmp("두자리"); let f = d.join("먼").join("Cartea"); let far = Some(f.as_path());
        let run = |v: Value| memory_do_in(&d, far, &v);
        // 앞서 문서 옆에 적은 공통: 읽고, 고치면 있던 자리에서
        let old = memory_do_in(&d, None, &json!({"op": "add", "text": "옛 공통"})).unwrap()["id"].clone();
        let was = std::fs::read(d.join("기억/공통.md")).unwrap();
        let new = run(json!({"op": "add", "text": "표지는 흰 바탕. sk-abcdefghijklmnopqrst"})).unwrap()["id"].clone();
        assert_ne!(old, new); assert_eq!(std::fs::read(d.join("기억/공통.md")).unwrap(), was, "옛 파일은 그대로");
        assert!(std::fs::read_to_string(f.join("공통.md")).unwrap().contains("[가림]"));
        run(json!({"op": "add", "text": "구조는 트러스", "project": "02"})).unwrap(); assert!(d.join("기억/프로젝트_02.md").is_file() && !f.join("프로젝트_02.md").exists());
        let m = memory_in(&d, far); assert_eq!(m["items"].as_array().unwrap().iter().filter(|x| x["far"] == true).count(), 1); assert_eq!(m["items"].as_array().unwrap().len(), 3);
        // 다른 문서 폴더에서도 공통이 보임
        let e = d.join("다른 문서"); assert_eq!(memory_in(&e, far)["items"].as_array().unwrap().len(), 1);
        run(json!({"op": "edit", "id": old, "text": "옛 공통 고침"})).unwrap(); assert!(std::fs::read_to_string(d.join("기억/공통.md")).unwrap().contains("옛 공통 고침"));
        run(json!({"op": "edit", "id": new, "text": "이제 2번 것", "project": "02"})).unwrap(); assert!(!std::fs::read_to_string(f.join("공통.md")).unwrap().contains("2번"));
        run(json!({"op": "delete", "id": new})).unwrap(); assert!(!f.join(".잠금").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn masks_keys_written_next_to_korean() {
        for k in [concat!("sk-", "ant-api03-abcdefghijklmnop"), concat!("xa", "i-abcdefghijklmnopqrst"), "AQ.Ab8abcdefghijklmnopqrst", concat!("AI", "zaabcdefghijklmnopqrstuvwxyz0123456")] {
            for t in [format!("키는{}입니다", k), format!("키 {}", k), format!("({})", k)] {
                assert_eq!(mask(&t, &[]), t.replace(k, "[가림]")); 
                let mut e = memo::Entry { text: t.clone(), ..Default::default() }; no_keys(&mut e); assert_eq!(e.text, t.replace(k, "[가림]"));
            }
        }
        assert_eq!(mask("전화는010-1234-5678입니다", &[]), "전화는[가림]입니다");
        assert_eq!(mask("task-force-planning-group-2026", &[]), "task-force-planning-group-2026");
    }
    #[test]
    fn masks_personal_values_only() {
        let m = mask(r"a@b.co 900101-1234567 02-123-4567 C:\Users\kim\x sk-abcdefghijklmnopqrst 2024-2026 6,000㎡ 1.95m", &[]);
        assert_eq!(m, r"[가림] [가림] [가림] [가림]\x [가림] 2024-2026 6,000㎡ 1.95m");
    }
    #[test]
    fn search_uses_built_in_cartea() {
        let d = tmp("find");
        std::env::set_var("PAS_CARTEA_FIND", d.join("없음"));
        let doc = json!({"PAS문서": 1, "배치표": {"판": {"w": 420, "h": 297, "cols": 12, "rows": 24}, "쪽": [{"구역": "P01", "이름": "구조", "블록": [{"k": "text", "c": 0, "n": 2, "r": 0, "m": 2, "text": "트러스 구조"}]}]}, "통합정보": {}, "편집": {}});
        let v = search(&doc, &d, None, "트러스를", "").unwrap();
        assert_eq!(v["by"], "cartea-find");
        assert_eq!(v["hits"][0]["page"], 1);
        assert_eq!(search(&doc, &d, None, "없는말", "").unwrap()["by"], "자체");
        assert!(ver("0.3.0") > ver(::cartea::VERSION) && ver("0.1.0") < ver(::cartea::VERSION) && ver("0.10.0") > ver("0.9.9") && ver("") == [0; 3]);
        let m = map(&doc, &d, None).unwrap();
        assert_eq!(m["uses"].as_array().unwrap().len(), 0);
        let _ = std::fs::remove_dir_all(&d);
    }
}
