//! 파일 메뉴 「패키지 만들기」 — 문서 · PDF · 페이지가 쓴 그림과 그 원본 · 글을 새 폴더 하나에 페이지별로 모음
//! - 자료소스와 문서 폴더는 읽기만. 쓰는 곳은 작가가 고른 폴더 안에 새로 만드는 폴더 하나 (있던 파일은 건드리지 않음)
//! - 「_만드는 중」 이름으로 만들다가 다 되면 제 이름으로 바꿈. 멈추거나 실패하면 그 폴더만 치움
//! - 묶음 안의 문서는 자료소스가 없는 PC에서도 열리게, 그림이 모두 옆의 「그림」 폴더를 가리킴 (지금 문서는 그대로)
use pas_core::dmap;
use pas_core::util::sv;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

/// 묶음 폴더의 이름은 모두 여기에만
pub mod names {
    pub const MARK: &str = "패키지";
    pub const WORK: &str = "_만드는 중";
    pub const DOC: &str = "1_문서";
    pub const PDF: &str = "2_PDF";
    pub const PAGES: &str = "3_페이지";
    pub const COMMON: &str = "공통";
    pub const PROJECT: &str = "프로젝트";
    /// 「빼기」한 묶음의 페이지 (문서를 넣을 때만 담음)
    pub const OUT: &str = " (뺀 묶음)";
    /// 고친 도형 · 등록한 칸을 svg 하나씩 (화면이 만든 것을 받아 담음)
    pub const SMART: &str = "4_스마트 오브젝트";
    pub const SHARED: &str = "_함께 쓴 그림";
    pub const TEXT: &str = "글.txt";
    pub const TABLE: &str = "표";
    pub const LIST: &str = "목록.csv";
    pub const FONTS: &str = "글꼴 목록.txt";
    pub const FONT_DIR: &str = "글꼴";
    /// 문서가 읽는 이름이라 바꾸면 안 됨
    pub const PICS: &str = "그림";
}
use names as n;

type R<T> = Result<T, (u16, String)>;
const STOP: &str = "멈췄습니다";
static LICENSE: &str = include_str!("../v9/글꼴/Pretendard_LICENSE.txt");

fn bad(s: &str) -> (u16, String) { (400, s.into()) }
fn io(p: &Path) -> impl Fn(std::io::Error) -> (u16, String) + '_ { move |e| (500, crate::fsname::why(&e, p)) }

// ───────────────────────── 차례 (한 번에 하나) ─────────────────────────
#[derive(Default)]
pub struct Job { stop: AtomicBool, say: Mutex<(String, usize, usize)> }
impl Job {
    fn on(&self) -> R<()> { if self.stop.load(SeqCst) { Err((499, STOP.into())) } else { Ok(()) } }
    fn say(&self, t: &str, at: usize, all: usize) -> R<()> { if let Ok(mut s) = self.say.lock() { *s = (t.into(), at, all); } self.on() }
}
#[derive(Default)]
struct State { job: Option<Arc<Job>>, pick: Option<PathBuf>, made: Option<PathBuf>, up: Option<PathBuf> }
static ST: Mutex<State> = Mutex::new(State { job: None, pick: None, made: None, up: None });
fn st() -> std::sync::MutexGuard<'static, State> { ST.lock().unwrap_or_else(|e| e.into_inner()) }
struct Turn;
impl Drop for Turn { fn drop(&mut self) { st().job = None; } }
fn turn() -> R<(Arc<Job>, Turn)> {
    let mut s = st();
    if s.job.is_some() { return Err((409, "다른 패키지를 만드는 중입니다. 끝난 뒤 다시 해 주세요".into())); }
    let j = Arc::new(Job::default());
    s.job = Some(j.clone());
    Ok((j, Turn))
}

// ───────────────────────── 모으기 ─────────────────────────
/// 묶음에 들어갈 파일 하나 (내용이 같으면 하나)
struct Item { path: PathBuf, from: String, size: u64, pages: BTreeSet<usize>, pic: Option<dmap::Pic> }
struct Use { page: usize, tag: String, file: String, at: Option<usize>, origin: Option<usize> }
struct Got { plan: Value, items: Vec<Item>, uses: Vec<Use>, specs: HashMap<(String, bool), usize>, out: Vec<bool>, none: Vec<String> }
pub struct From<'a> { pub dir: &'a Path, pub src: &'a Path, pub old: &'a dyn Fn(&str) -> Option<PathBuf>, pub up: Option<PathBuf> }

/// 「그림」 자리에 놓인 그림 값을 모두 (칸 · 복합 칸 조각 · 내 견본)
fn specs(v: &mut Value, f: &mut dyn FnMut(&mut Value)) {
    match v {
        Value::Array(a) => a.iter_mut().for_each(|x| specs(x, f)),
        Value::Object(o) => for (k, x) in o.iter_mut() { if k == "그림" && x["파일"].as_str().map(|s| !s.is_empty()).unwrap_or(false) { f(x); } else { specs(x, f); } },
        _ => {}
    }
}
fn find(fr: &From, gmap: &Value, file: &str, added: bool) -> Option<PathBuf> {
    let last = file.rsplit(['/', '\\']).next().unwrap_or(file);
    if added { if let Some(p) = fr.up.as_ref().map(|d| d.join(crate::fsname::clean(last, "그림"))).filter(|p| p.is_file()) { return Some(p); } }
    let m = gmap[file].as_str().unwrap_or(file);
    let bases: [&Path; 2] = if added { [fr.dir, fr.src] } else { [fr.src, fr.dir] };
    let ok = |b: &Path, r: &str| crate::web::safe_join(b, r).filter(|p| p.is_file());
    bases.iter().find_map(|b| ok(b, m)).or_else(|| if added { ok(fr.dir, &format!("{}/{}", n::PICS, last)).or_else(|| (fr.old)(m)) } else { None })
}
fn digest(p: &Path) -> std::io::Result<String> {
    use md5::{Digest, Md5};
    let (mut f, mut h, mut b) = (std::fs::File::open(p)?, Md5::new(), vec![0u8; 1 << 20]);
    loop { let k = f.read(&mut b)?; if k == 0 { break; } h.update(&b[..k]); }
    Ok(h.finalize().iter().map(|x| format!("{:02x}", x)).collect())
}
fn gather(doc: &Value, fr: &From, job: &Job) -> R<Got> {
    job.say("문서를 읽는 중", 0, 0)?;
    let plan = crate::mapfs::baked(doc, fr.src, fr.dir).map_err(|e| (400u16, e))?;
    let gmap = &doc["그림"];
    // 쓴 그림의 파일 길
    let mut want: Vec<(String, bool)> = vec![];
    let mut slots = dmap::slots(&plan);
    // 파일을 못 찾은 칸은 위에서 비워지므로, 문서에 적힌 자리로 되살려 「찾지 못함」으로 알림
    for s in dmap::slots(&doc["배치표"]) { if find(fr, gmap, &s.file, s.added).is_none() && !slots.iter().any(|x| x.page == s.page && x.tag == s.tag && x.file == s.file) { slots.push(s); } }
    slots.sort_by_key(|s| s.page);
    for s in &slots { let k = (s.file.clone(), s.added); if !want.contains(&k) { want.push(k); } }
    specs(&mut doc["배치표"].clone(), &mut |x| { let k = (sv(&x["파일"]), x["추가"].as_bool() == Some(true)); if !want.contains(&k) { want.push(k); } });
    let paths: Vec<Option<PathBuf>> = want.iter().map(|(f, a)| find(fr, gmap, f, *a)).collect();
    let from = |p: &Path| if p.starts_with(fr.src) { format!("자료소스/{}", crate::mapfs::rel(fr.src, p)) } else if p.starts_with(fr.dir) { format!("문서 폴더/{}", crate::mapfs::rel(fr.dir, p)) } else if fr.up.as_ref().map(|u| p.starts_with(u)).unwrap_or(false) { "화면에서 넣은 그림".into() } else { "앞서 쓰던 문서 폴더".into() };
    // 자료소스의 그림을 재 둠: 문서에 들어간 그림의 원본을 내용으로 찾음
    let need = paths.iter().flatten().any(|p| !p.starts_with(fr.src));
    let mut origins: Vec<(PathBuf, dmap::Pic)> = vec![];
    if need && fr.src.is_dir() {
        let mut l = vec![];
        crate::mapfs::walk(fr.src, 0, &mut l, &mut 0);
        for (i, c) in l.chunks(16).enumerate() {
            job.say("자료소스에서 원본을 찾는 중", i * 16, l.len())?;
            origins.extend(c.iter().cloned().zip(crate::mapfs::measure_all(c)).filter_map(|(p, m)| Some((p, m?))));
        }
    }
    let (mut items, mut by): (Vec<Item>, HashMap<String, usize>) = (vec![], HashMap::new());
    let mut add = |p: PathBuf, m: Option<dmap::Pic>| -> Option<usize> {
        let key = match &m { Some(m) => m.md5.clone(), None => digest(&p).ok()? };
        if let Some(i) = by.get(&key) { return Some(*i); }
        items.push(Item { from: from(&p), size: std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0), path: p, pages: BTreeSet::new(), pic: m });
        by.insert(key, items.len() - 1);
        Some(items.len() - 1)
    };
    let (mut at, mut org, mut spec) = (vec![None; want.len()], vec![None; want.len()], HashMap::new());
    for (i, p) in paths.iter().enumerate() {
        job.say("쓴 그림을 모으는 중", i, want.len())?;
        let Some(p) = p else { continue };
        let m = crate::mapfs::measure_all(std::slice::from_ref(p)).pop().flatten();
        let mine = m.clone().filter(|_| !p.starts_with(fr.src));
        // 내용까지 같은 원본이 있으면 원본의 이름으로
        let same = mine.as_ref().and_then(|m| origins.iter().find(|o| o.1.md5 == m.md5)).map(|o| o.0.clone());
        let near = if same.is_some() { None } else { mine.as_ref().and_then(|m| origins.iter().filter(|o| dmap::similar(m, &o.1) && o.1.w * o.1.h >= m.w * m.h).max_by_key(|o| o.1.w as u64 * o.1.h as u64)).cloned() };
        at[i] = add(same.unwrap_or_else(|| p.clone()), m);
        if let Some(a) = at[i] { spec.insert(want[i].clone(), a); }
        org[i] = near.and_then(|(p, m)| add(p, Some(m)));
    }
    let uses: Vec<Use> = slots.iter().map(|s| { let i = want.iter().position(|w| w.0 == s.file && w.1 == s.added); Use { page: s.page, tag: s.tag.clone(), file: s.file.clone(), at: i.and_then(|i| at[i]), origin: i.and_then(|i| org[i]) } }).collect();
    for u in &uses { for i in [u.at, u.origin].into_iter().flatten() { items[i].pages.insert(u.page); } }
    let off = pas_core::range::dropped_zones(&doc["통합정보"]);
    let out = plan["쪽"].as_array().into_iter().flatten().map(|p| off.contains(&sv(&p["구역"]))).collect();
    // 문서에 넣은 그림인데 디스크에 아직 없는 것 (화면이 올려 줌)
    let none = want.iter().zip(&paths).filter(|(w, p)| w.1 && p.is_none()).map(|(w, _)| w.0.clone()).collect();
    Ok(Got { plan, items, uses, specs: spec, out, none })
}

/// 문서가 쓰는 글꼴 이름 (가나다)
fn fonts(doc: &Value, plan: &Value) -> Vec<String> {
    fn go(v: &Value, o: &mut BTreeSet<String>) {
        match v {
            Value::Object(m) => for (k, x) in m { match x.as_str() { Some(s) if ["ff", "f", "lff", "글꼴"].contains(&k.as_str()) => { let s = s.split(',').next().unwrap_or("").trim().trim_matches(['\'', '"']); if !s.is_empty() { o.insert(s.into()); } } _ => go(x, o) } },
            Value::Array(a) => a.iter().for_each(|x| go(x, o)),
            _ => {}
        }
    }
    let mut o = BTreeSet::from(["Pretendard".to_string()]);
    go(&plan["쪽"], &mut o); go(&doc["통합정보"]["글자스타일"], &mut o);
    o.into_iter().collect()
}
fn hidden(b: &Value) -> bool { b["칸꾸밈"]["cop"].as_f64().map(|c| c <= 0.0).unwrap_or(false) }
fn csv(rows: &[Vec<String>]) -> Vec<u8> {
    let q = |s: &String| if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.clone() };
    // 앞의 표시(BOM)가 있어야 엑셀이 한글을 바로 읽음
    let mut o = String::from("\u{feff}");
    for r in rows { o += &r.iter().map(q).collect::<Vec<_>>().join(","); o += "\r\n"; }
    o.into_bytes()
}
/// 한 페이지의 글 (all = 숨긴 칸도)
fn text_of(no: usize, p: &Value, all: bool) -> (String, Vec<Vec<Vec<String>>>) {
    let (mut t, mut tables) = (format!("{}페이지", no), vec![]);
    let head: Vec<String> = [sv(&p["이름"]), sv(&p["대제목"]), sv(&p["머리"]["글"])].into_iter().filter(|x| !x.trim().is_empty()).collect();
    if !head.is_empty() { t += &format!("  {}", head.join(" · ")); }
    t += "\n";
    for (i, b) in p["블록"].as_array().into_iter().flatten().enumerate() {
        if hidden(b) && !all { continue; }
        let tag = Some(sv(&b["이름표"])).filter(|x| !x.is_empty()).unwrap_or_else(|| format!("{}번째 칸", i + 1));
        let label = sv(&b["label"]);
        let mut body: Vec<String> = vec![sv(&b["text"])];
        for c in b["자료"]["칸"].as_array().into_iter().flatten() { body.push(sv(&c["text"])); }
        let rows: Vec<Vec<String>> = b["자료"]["표"].as_array().into_iter().flatten().filter_map(|r| r.as_array().map(|r| r.iter().map(sv).collect())).collect();
        if !rows.is_empty() { tables.push(rows); body.push(format!("(표는 {}_{}.csv)", n::TABLE, tables.len())); }
        body.retain(|x| !x.trim().is_empty());
        let named = !label.is_empty() && label != tag;
        if body.is_empty() && !named { continue; }
        t += &format!("\n[{}]{}{}\n", tag, if named { format!(" {}", label) } else { String::new() }, if hidden(b) { " (숨긴 칸)" } else { "" });
        for x in body { t += x.trim_end(); t.push('\n'); }
    }
    (t.replace("\r\n", "\n").replace('\n', "\r\n"), tables)
}

// ───────────────────────── 쓰기 ─────────────────────────
/// 폴더 · 파일 이름 (빈칸은 하나로, 길이는 줄임: 윈도우 탐색기가 긴 길을 못 여는 일을 줄이려고)
fn short(s: &str, empty: &str) -> String {
    let s: String = s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect();
    crate::fsname::clean(&s, empty)
}
/// 폴더마다 이미 쓴 이름을 기억해 겹치지 않게
#[derive(Default)]
struct Names(HashMap<PathBuf, HashSet<String>>);
impl Names {
    fn get(&mut self, dir: &Path, want: &str) -> PathBuf {
        let (stem, ext) = match want.rsplit_once('.') { Some((a, b)) if !a.is_empty() && b.len() <= 5 => (a.to_string(), format!(".{}", b)), _ => (want.to_string(), String::new()) };
        let stem: String = crate::fsname::clean(&stem.chars().take(60).collect::<String>(), "그림");
        let set = self.0.entry(dir.to_path_buf()).or_default();
        let name = (1..).map(|i| if i == 1 { format!("{}{}", stem, ext) } else { format!("{} ({}){}", stem, i, ext) }).find(|x| set.insert(x.to_lowercase())).unwrap_or_default();
        dir.join(name)
    }
}
fn copy(from: &Path, to: &Path, job: &Job) -> R<u64> {
    if let Some(d) = to.parent() { std::fs::create_dir_all(d).map_err(io(d))?; }
    let mut a = std::fs::File::open(from).map_err(io(from))?;
    let mut b = std::fs::OpenOptions::new().write(true).create_new(true).open(to).map_err(io(to))?;
    let (mut buf, mut n) = (vec![0u8; 1 << 20], 0);
    loop { job.on()?; let k = a.read(&mut buf).map_err(io(from))?; if k == 0 { break; } b.write_all(&buf[..k]).map_err(io(to))?; n += k as u64; }
    Ok(n)
}
fn put(to: &Path, data: &[u8]) -> R<()> {
    if let Some(d) = to.parent() { std::fs::create_dir_all(d).map_err(io(d))?; }
    std::fs::OpenOptions::new().write(true).create_new(true).open(to).and_then(|mut f| f.write_all(data)).map_err(io(to))
}
/// 만드는 동안의 폴더: 끝까지 못 가면 이 폴더만 치움
struct Work(Option<PathBuf>);
impl Drop for Work { fn drop(&mut self) { if let Some(p) = self.0.take() { let _ = std::fs::remove_dir_all(p); } } }

#[derive(Default)]
pub struct Opt { pub smart: bool, pub name: String, pub doc: bool, pub font: bool, pub pdf: Option<PathBuf>, pub pdf_why: String }

pub fn make(doc: &Value, fr: &From, at: &Path, o: &Opt, job: &Job) -> R<(PathBuf, Value)> {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    if !at.is_dir() { return Err((404, "고른 폴더를 찾지 못했습니다. 폴더를 다시 골라 주세요".into())); }
    if real(at).starts_with(real(fr.src)) { return Err(bad("자료소스 안에는 만들지 않습니다. 다른 폴더를 골라 주세요")); }
    let mut g = gather(doc, fr, job)?;
    if !o.doc { // 문서를 빼고 남에게 줄 때는 뺀 묶음도 넣지 않음
        let out = std::mem::take(&mut g.out);
        let off = |p: usize| out.get(p) == Some(&true);
        g.uses.retain(|u| !off(u.page)); g.items.iter_mut().for_each(|i| i.pages.retain(|p| !off(*p)));
        g.out = out;
    }
    let g = g;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let name = short(&o.name, "포트폴리오");
    let free = |base: String| (1..).map(|i| at.join(if i == 1 { base.clone() } else { format!("{} ({})", base, i) })).find(|p| !p.exists()).unwrap_or_else(|| at.join(&base));
    let root = free(format!("{}_{}", n::WORK, stamp));
    std::fs::create_dir(&root).map_err(io(at))?;
    let mut work = Work(Some(root.clone()));
    let (mut files, mut bytes, mut lost) = (0usize, 0u64, vec![]);
    let rel = |p: &Path| crate::mapfs::rel(&root, p);
    let mut nm = Names::default();
    // 페이지 폴더
    let pages = dmap::pages(&g.plan);
    let wide = if pages.len() > 99 { 3 } else { 2 };
    let mut pj: BTreeMap<String, String> = BTreeMap::new();
    let dirs: Vec<PathBuf> = pages.iter().enumerate().map(|(i, p)| {
        let id = sv(&p["project"]);
        let off = g.out.get(i) == Some(&true);
        let top = pj.entry(id.clone()).or_insert_with(|| {
            if id == "공통" { return n::COMMON.into(); }
            let s = [&doc["통합정보"]["프로젝트정보"][&id]["짧은이름"], &doc["통합정보"]["프로젝트정보"][&id]["이름"], &g.plan["프로젝트"][format!("P{}", id)]["이름"]].into_iter().map(sv).find(|x| !x.trim().is_empty()).unwrap_or_default();
            let no = id.trim_start_matches('0');
            if s.is_empty() { format!("{}{}", n::PROJECT, no) } else { format!("{}{}_{}", n::PROJECT, no, short(&s, "이름 없음")) }
        });
        let t = Some(sv(&p["title"])).filter(|x| !x.trim().is_empty()).unwrap_or_else(|| sv(&p["name"]));
        root.join(n::PAGES).join(format!("{}{}", top, if off { n::OUT } else { "" })).join(format!("{:0w$}_{}", i + 1, short(&t, "제목 없음"), w = wide))
    }).collect();
    // 그림: 한 페이지만 쓰면 그 페이지에, 여러 페이지가 쓰면 함께 쓴 곳에 한 벌
    let mut put_at: Vec<Option<PathBuf>> = vec![None; g.items.len()];
    let mut why: HashMap<usize, String> = HashMap::new();
    for (i, it) in g.items.iter().enumerate() {
        let file = it.path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        job.say(&file, i, g.items.len())?;
        if it.pages.is_empty() { continue; }
        let d = if it.pages.len() == 1 { it.pages.iter().next().and_then(|p| dirs.get(*p)).cloned() } else { None }.unwrap_or_else(|| root.join(n::PAGES).join(n::SHARED));
        let to = nm.get(&d, &file);
        match copy(&it.path, &to, job) {
            Ok(b) => { files += 1; bytes += b; put_at[i] = Some(to); }
            Err(e) if e.0 == 499 => return Err(e),
            // 못 읽은 그림은 목록에 적고 계속. 쓸 자리의 문제면 그만둠
            Err(e) => { let _ = std::fs::remove_file(&to); if std::fs::File::open(&it.path).and_then(|mut f| f.read(&mut [0u8; 16])).is_ok() { return Err(e); } why.insert(i, e.1); }
        }
    }
    // 글 · 표
    for (i, p) in g.plan["쪽"].as_array().into_iter().flatten().enumerate() {
        job.on()?;
        if !o.doc && g.out.get(i) == Some(&true) { continue; }
        let Some(d) = dirs.get(i) else { break };
        let (t, tables) = text_of(i + 1, p, o.doc);
        let mut l = vec![(nm.get(d, n::TEXT), [b"\xef\xbb\xbf", t.as_bytes()].concat())];
        for (k, x) in tables.iter().enumerate() { l.push((nm.get(d, &format!("{}_{}.csv", n::TABLE, k + 1)), csv(x))); }
        for (to, data) in l { files += 1; bytes += data.len() as u64; put(&to, &data)?; }
    }
    // 문서: 그림이 모두 옆의 「그림」 폴더를 가리키게 고친 사본
    if o.doc {
        job.say("문서", 0, 0)?;
        let d = root.join(n::DOC);
        let mut in_doc: HashMap<usize, String> = HashMap::new();
        let mut l: Vec<usize> = g.specs.values().copied().collect::<BTreeSet<_>>().into_iter().collect();
        l.retain(|i| !why.contains_key(i));
        for (k, i) in l.iter().enumerate() {
            let it = &g.items[*i];
            let file = it.path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            job.say(&format!("문서의 그림 {}", file), k, l.len())?;
            let to = nm.get(&d.join(n::PICS), &file);
            bytes += copy(&it.path, &to, job)?; files += 1;
            in_doc.insert(*i, to.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
        }
        let mut v = doc.clone();
        let mut map = serde_json::Map::new();
        specs(&mut v["배치표"], &mut |x| {
            let k = (sv(&x["파일"]), x["추가"].as_bool() == Some(true));
            let Some(f) = g.specs.get(&k).and_then(|i| in_doc.get(i)) else { return };
            map.insert(format!("추가그림/{}", f), json!(format!("{}/{}", n::PICS, f)));
            x["파일"] = json!(format!("추가그림/{}", f)); x["추가"] = json!(true);
        });
        v["그림"] = Value::Object(map);
        // 배치표가 달라졌으니 여는 쪽이 이 배치표를 바탕으로 삼게 (편집은 이미 배치표에 굳어 있음)
        if v["바탕"].is_object() { v["바탕"]["지문"] = json!("패키지"); }
        let data = v.to_string().into_bytes();
        files += 1; bytes += data.len() as u64;
        put(&d.join(format!("{}{}", name, pas_core::docname::EXT)), &data)?;
    }
    // 스마트 오브젝트: 화면이 올려 둔 파일을 이름 그대로 (svg · 등록한 칸의 json)
    if let Some(d) = fr.up.as_ref().filter(|_| o.smart).map(|d| d.join(n::SMART)).filter(|d| d.is_dir()) {
        let mut l: Vec<PathBuf> = std::fs::read_dir(&d).map_err(io(&d))?.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
        l.sort();
        for (k, p) in l.iter().enumerate() {
            let file = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            job.say(&format!("스마트 오브젝트 {}", file), k, l.len())?;
            bytes += copy(p, &nm.get(&root.join(n::SMART), &file), job)?; files += 1;
        }
    }
    // PDF
    if let Some(p) = &o.pdf {
        job.say("PDF", 0, 0)?;
        bytes += copy(p, &root.join(n::PDF).join(format!("{}.pdf", name)), job)?; files += 1;
    }
    // 글꼴
    let fl = fonts(doc, &g.plan);
    let mut t = String::from("이 문서가 쓰는 글꼴입니다.\n글꼴 파일은 저작권 때문에 넣지 않았습니다. 다른 PC에서 열 때는 같은 글꼴을 설치해 주세요.\n");
    if o.font { t += &format!("Pretendard는 무료로 나눠 쓸 수 있는 글꼴이라 「{}」 폴더에 라이선스 글과 함께 넣었습니다.\n", n::FONT_DIR); }
    t += "\n"; for f in &fl { t += &format!("- {}\n", f); }
    put(&root.join(n::FONTS), &[b"\xef\xbb\xbf", t.replace('\n', "\r\n").as_bytes()].concat())?; files += 1;
    if o.font {
        let d = root.join(n::FONT_DIR);
        put(&d.join("PretendardVariable.woff2"), crate::sian_build::FONT_WOFF2)?; put(&d.join("Pretendard 라이선스.txt"), LICENSE.as_bytes())?;
        files += 2; bytes += crate::sian_build::FONT_WOFF2.len() as u64;
    }
    // 목록
    let mut rows = vec![["페이지", "페이지 이름", "칸", "상태", "패키지 안의 파일", "원본 자리", "가로 px", "세로 px", "크기 KB"].map(String::from).to_vec()];
    let title = |p: usize| pages.get(p).map(|x| Some(sv(&x["title"])).filter(|t| !t.is_empty()).unwrap_or_else(|| sv(&x["name"]))).unwrap_or_default();
    for u in &g.uses {
        let mut one = |i: Option<usize>, ok: &str| {
            let mut r = vec![(u.page + 1).to_string(), title(u.page), u.tag.clone()];
            match i.and_then(|i| put_at[i].as_ref().map(|p| (p, &g.items[i]))) {
                Some((p, it)) => { let px = |f: fn(&dmap::Pic) -> u32| it.pic.as_ref().map(|m| f(m).to_string()).unwrap_or_default(); r.extend([ok.into(), rel(p), it.from.clone(), px(|m| m.w), px(|m| m.h), (it.size / 1024).max(1).to_string()]); }
                None => {
                    let w = i.and_then(|i| why.get(&i)).cloned().unwrap_or_else(|| "찾지 못함".into());
                    lost.push(json!({"쪽": u.page + 1, "칸": u.tag, "파일": u.file, "까닭": w}));
                    r.extend([w, String::new(), u.file.clone(), String::new(), String::new(), String::new()]);
                }
            }
            rows.push(r);
        };
        one(u.at, "쓴 그림");
        if u.origin.is_some() { one(u.origin, "비슷한 원본"); }
    }
    if o.pdf.is_none() && !o.pdf_why.is_empty() { rows.push(vec![String::new(), String::new(), "PDF".into(), format!("만들지 못함: {}", o.pdf_why)]); }
    put(&root.join(n::LIST), &csv(&rows))?; files += 1;
    // 다 됐으면 제 이름으로
    job.say("마무리하는 중", 0, 0)?;
    let done = free(format!("{}_{}_{}", name, n::MARK, stamp));
    let mut r = std::fs::rename(&root, &done);
    for _ in 0..10 { if r.is_ok() { break; } std::thread::sleep(std::time::Duration::from_millis(300)); r = std::fs::rename(&root, &done); } // 백신이 잠깐 잡고 있는 때
    r.map_err(io(&done))?;
    work.0 = None;
    Ok((done.clone(), json!({"길": show(&done), "이름": done.file_name().map(|s| s.to_string_lossy().to_string()), "파일수": files, "크기": bytes, "빠짐": lost, "글꼴": fl})))
}
fn show(p: &Path) -> String { p.to_string_lossy().trim_start_matches(r"\\?\").to_string() }

/// 고른 폴더가 있는 디스크의 빈 자리 (모르면 없음)
fn space(p: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        extern "system" { fn GetDiskFreeSpaceExW(dir: *const u16, mine: *mut u64, all: *mut u64, free: *mut u64) -> i32; }
        let w: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
        let mut n = 0u64;
        // SAFETY: 0으로 끝나는 길과 살아 있는 자리 하나. 나머지 둘은 안 받음
        let ok = unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut n, std::ptr::null_mut(), std::ptr::null_mut()) };
        return (ok != 0).then_some(n);
    }
    #[cfg(not(windows))]
    { let _ = p; None }
}
fn read_doc(body: &[u8]) -> R<Value> {
    let mut out = Vec::with_capacity(body.len());
    match crate::lite::expand(body, &mut out, false) { Ok(Ok(())) => {} _ => return Err((500, "문서의 도형을 읽지 못했습니다. PAS를 다시 켠 뒤 해 주세요".into())) }
    let v: Value = serde_json::from_slice(&out).map_err(|_| bad("문서를 읽지 못했습니다"))?;
    if v["doc"]["배치표"]["쪽"].as_array().map(|a| a.is_empty()).unwrap_or(true) { return Err(bad("담을 페이지가 없습니다")); }
    Ok(v)
}
fn drop_up() { let p = st().up.take(); if let Some(p) = p { let _ = std::fs::remove_dir_all(p); } }

/// 화면의 부름: look(무엇이 들어가나) · pick(폴더 고르기) · pic(저장 안 한 그림 올리기) · make · now · stop · open
pub fn api(method: &str, path: &str, q: &dyn Fn(&str) -> String, dir: &Path, src: &Path, old: &dyn Fn(&str) -> Option<PathBuf>, body: &[u8]) -> R<Value> {
    let what = path.trim_start_matches("/api/pack/");
    if (what == "now") != (method == "GET") { return Err((405, "모르는 일".into())); }
    match what {
        "now" => {
            let j = st().job.clone();
            let (t, a, b) = j.as_ref().and_then(|j| j.say.lock().ok().map(|s| s.clone())).unwrap_or_default();
            Ok(json!({"하는중": j.is_some(), "말": t, "한것": a, "모두": b}))
        }
        "stop" => { if let Some(j) = &st().job { j.stop.store(true, SeqCst); } Ok(json!({"ok": true})) }
        "pick" => {
            let at = st().pick.clone().filter(|p| p.is_dir()).unwrap_or_else(|| dir.to_path_buf());
            if let Some(p) = crate::winsys::pick_dir("패키지를 만들 폴더", &at).map_err(|e| (409u16, e))? {
                let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
                if real(&p).starts_with(real(src)) { return Err(bad("자료소스 안에는 만들지 않습니다. 다른 폴더를 골라 주세요")); }
                st().pick = Some(p);
            }
            let p = st().pick.clone();
            Ok(p.map(|p| json!({"길": show(&p), "빈자리": space(&p)})).unwrap_or(json!({})))
        }
        "look" => {
            let v = read_doc(body)?;
            let (job, _t) = turn()?;
            drop_up();
            let g = gather(&v["doc"], &From { dir, src, old, up: None }, &job)?;
            let on = |f: &dyn Fn(&Item) -> bool| g.items.iter().filter(|i| f(i)).map(|i| i.size).sum::<u64>();
            let in_doc: HashSet<usize> = g.specs.values().copied().collect();
            let miss: Vec<Value> = g.uses.iter().filter(|u| u.at.is_none()).map(|u| json!({"쪽": u.page + 1, "칸": u.tag, "파일": u.file})).collect();
            let p = st().pick.clone().filter(|p| p.is_dir());
            Ok(json!({"쪽수": dmap::pages(&g.plan).len(), "그림수": g.items.iter().filter(|i| !i.pages.is_empty()).count(), "크기": on(&|i| !i.pages.is_empty()), "문서크기": in_doc.iter().map(|i| g.items[*i].size).sum::<u64>() + v["doc"].to_string().len() as u64,
                "글꼴크기": crate::sian_build::FONT_WOFF2.len(), "빠짐": miss, "올릴": g.none, "글꼴": fonts(&v["doc"], &g.plan), "길": p.as_ref().map(|p| show(p)), "빈자리": p.as_ref().and_then(|p| space(p))}))
        }
        "pic" => {
            let name = crate::fsname::clean(&q("name"), "그림");
            if body.is_empty() { return Err(bad("빈 그림")); }
            let d = { let mut s = st(); s.up.get_or_insert_with(|| std::env::temp_dir().join(format!("pas_pack_{}_{}", std::process::id(), chrono::Local::now().format("%H%M%S%3f")))).clone() };
            let d = if q("smart") == "1" { if !crate::fsname::has_ext(Path::new(&name), &[".svg", ".json"]) { return Err(bad("svg나 json만 담습니다")); } d.join(n::SMART) } else { d };
            std::fs::create_dir_all(&d).map_err(io(&d))?;
            std::fs::write(d.join(&name), body).map_err(io(&d))?;
            Ok(json!({"ok": true}))
        }
        "make" => {
            let v = read_doc(body)?;
            let at = st().pick.clone().ok_or_else(|| bad("폴더를 먼저 골라 주세요"))?;
            // 방금 만든 PDF만 (내보내기 폴더의 「출력_시각」 안)
            let pdf = v["pdf"].as_str().filter(|p| p.starts_with("출력_") && p.to_lowercase().ends_with(".pdf")).and_then(|p| crate::web::safe_join(dir, p)).filter(|p| p.is_file());
            let o = Opt { smart: v["스마트"] == json!(true), name: sv(&v["name"]), doc: v["문서"] == json!(true), font: v["글꼴"] == json!(true), pdf, pdf_why: sv(&v["pdf못함"]) };
            let (job, _t) = turn()?;
            let up = st().up.clone();
            let r = make(&v["doc"], &From { dir, src, old, up }, &at, &o, &job);
            drop_up();
            let (p, out) = r?;
            // 옮겨 담은 PDF의 앞자리는 치움 (우리가 방금 만든 그 파일과, 비었으면 그 폴더만)
            if let Some(f) = &o.pdf { let _ = std::fs::remove_file(f); if let Some(d) = f.parent() { let _ = std::fs::remove_dir(d); } }
            crate::winsys::note(&format!("패키지를 만들었습니다: {}", show(&p)));
            st().made = Some(p);
            Ok(out)
        }
        "open" => { let p = st().made.clone().filter(|p| p.is_dir()).ok_or((404u16, "만든 폴더를 찾지 못했습니다".to_string()))?; crate::winsys::open_dir(&p).map_err(|e| (500u16, e.to_string()))?; Ok(json!({"ok": true})) }
        _ => Err((404, "모르는 일".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pic(p: &Path, seed: u32, w: u32, h: u32) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        image::RgbImage::from_fn(w, h, |x, y| { let (x, y) = (x * 400 / w, y * 300 / h); image::Rgb([((x / 40 * seed) % 7 * 36) as u8, ((y / 30 * (seed + 2)) % 5 * 50) as u8, ((x / 50 + y / 50) % 2 * 200) as u8]) }).save(p).unwrap();
    }
    fn tree(d: &Path) -> Vec<String> { fn go(b: &Path, d: &Path, o: &mut Vec<String>) { for e in std::fs::read_dir(d).unwrap().flatten() { let p = e.path(); if p.is_dir() { go(b, &p, o) } else { o.push(crate::mapfs::rel(b, &p)) } } } let mut o = vec![]; go(d, d, &mut o); o.sort(); o }
    struct Box(PathBuf);
    impl Drop for Box { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    fn setup(tag: &str) -> (Box, PathBuf, PathBuf, PathBuf, Value) {
        let r = std::env::temp_dir().join(format!("pas_pack_t_{}_{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        let (dir, src, out) = (r.join("문서"), r.join("자료소스"), r.join("고른 곳"));
        for d in [&dir, &src, &out] { std::fs::create_dir_all(d).unwrap(); }
        pic(&src.join("01-견본/전경.png"), 3, 800, 600); pic(&src.join("01-견본/평면.png"), 5, 800, 600); pic(&src.join("02-다른/단면.png"), 4, 400, 300);
        std::fs::create_dir_all(dir.join("그림")).unwrap();
        std::fs::copy(src.join("01-견본/평면.png"), dir.join("그림/n1.png")).unwrap();
        let b = |tag: &str, sp: Value| json!({"k": "img", "이름표": tag, "c": 0, "n": 4, "r": 0, "m": 4, "그림": sp});
        let doc = json!({"PAS문서": 1, "바탕": {"지문": "옛것", "이름": "x"}, "그림": {"추가그림/n1.png": "그림/n1.png"}, "통합정보": {"프로젝트정보": {"01": {"짧은이름": "견본 도서관"}}}, "기록": [],
            "편집": {"img": {"1_2": null}, "도장": [{"번호": 1, "칸": "0_0", "쪽": 0, "메모": "확인"}]},
            "배치표": {"쪽": [
                {"구역": "공통", "이름": "표지", "대제목": "첫 페이지", "블록": [b("큰 그림", json!({"파일": "01-견본/전경.png", "자르기": [0.1, 0.0, 0.9, 1.0]})), {"k": "txt", "이름표": "이름", "text": "가나다\n라마", "c": 0, "n": 4, "r": 5, "m": 2, "칸꾸밈": {"ff": "Noto Sans KR"}}, {"k": "txt", "이름표": "숨김", "text": "숨긴 글", "c": 0, "n": 4, "r": 8, "m": 2, "칸꾸밈": {"cop": 0}}]},
                {"구역": "P01", "이름": "배치", "대제목": "배치도 / 1", "블록": [b("전경", json!({"파일": "01-견본/전경.png"})), b("평면", json!({"파일": "추가그림/n1.png", "추가": true})), b("없음", json!({"파일": "01-견본/없는 것.png"})), {"k": "tbl", "이름표": "표", "c": 0, "n": 4, "r": 5, "m": 2, "자료": {"표": [["가", "나,다"], ["1", "큰\"말\""]]}}]}
            ]}});
        (Box(r), dir, src, out, doc)
    }
    #[test]
    fn collects_by_page() {
        let (_k, dir, src, out, doc) = setup("a");
        std::fs::write(out.join("있던 것.txt"), b"x").unwrap();
        let old = |_: &str| None;
        let fr = From { dir: &dir, src: &src, old: &old, up: None };
        let before = (tree(&src), tree(&dir));
        let (p, v) = make(&doc, &fr, &out, &Opt { name: "내 문서".into(), doc: true, pdf_why: "브라우저 없음".into(), ..Default::default() }, &Job::default()).unwrap();
        assert_eq!((tree(&src), tree(&dir)), before); assert_eq!(std::fs::read(out.join("있던 것.txt")).unwrap(), b"x");
        assert!(p.file_name().unwrap().to_string_lossy().starts_with("내 문서_패키지_"));
        assert_eq!(tree(&p), ["1_문서/그림/전경.png", "1_문서/그림/평면.png", "1_문서/내 문서.folc", "3_페이지/_함께 쓴 그림/전경.png", "3_페이지/공통/01_첫 페이지/글.txt", "3_페이지/프로젝트1_견본 도서관/02_배치도 _ 1/글.txt", "3_페이지/프로젝트1_견본 도서관/02_배치도 _ 1/평면.png", "3_페이지/프로젝트1_견본 도서관/02_배치도 _ 1/표_1.csv", "글꼴 목록.txt", "목록.csv"]);
        assert_eq!(v["빠짐"].as_array().unwrap().len(), 1); assert_eq!(v["글꼴"], json!(["Noto Sans KR", "Pretendard"]));
        assert_eq!(v["파일수"].as_u64().unwrap() as usize, tree(&p).len());
        let list = std::fs::read_to_string(p.join("목록.csv")).unwrap();
        assert!(list.contains("없는 것.png") && list.contains("찾지 못함") && list.contains("자료소스/01-견본/평면.png") && list.contains("브라우저 없음"), "{}", list);
        let t = std::fs::read_to_string(p.join("3_페이지/공통/01_첫 페이지/글.txt")).unwrap(); assert!(t.contains("라마") && t.contains("(숨긴 칸)"));
        assert!(std::fs::read_to_string(p.join("3_페이지/프로젝트1_견본 도서관/02_배치도 _ 1/표_1.csv")).unwrap().contains("가,\"나,다\"\r\n1,\"큰\"\"말\"\"\""));
        // 묶음 안의 문서는 자료소스 없이 그 폴더만으로 그림을 다 찾고, 자르기와 도장이 남음
        let d: Value = serde_json::from_slice(&std::fs::read(p.join("1_문서/내 문서.folc")).unwrap()).unwrap();
        let none = out.join("없는 자료소스");
        let g = gather(&d, &From { dir: &p.join("1_문서"), src: &none, old: &old, up: None }, &Job::default()).unwrap();
        assert_eq!(g.uses.iter().filter(|u| u.at.is_none()).count(), 1);
        assert_eq!(g.plan["쪽"][0]["블록"][0]["그림"]["자르기"], json!([0.1, 0.0, 0.9, 1.0]));
        assert_eq!(pas_core::doc::load_value(d, "x").unwrap().doc.v["편집"]["도장"].as_array().unwrap().len(), 1);
    }
    #[test]
    fn without_document() {
        let (_k, dir, src, out, doc) = setup("b");
        let old = |_: &str| None;
        let pdf = dir.join("p.pdf"); std::fs::write(&pdf, b"%PDF").unwrap();
        let (p, _) = make(&doc, &From { dir: &dir, src: &src, old: &old, up: None }, &out, &Opt { name: "a".into(), font: true, pdf: Some(pdf.clone()), ..Default::default() }, &Job::default()).unwrap();
        let l = tree(&p);
        assert!(!l.iter().any(|f| f.ends_with(".folc") || f.starts_with(n::DOC))); assert!(l.contains(&"2_PDF/a.pdf".to_string()) && l.contains(&"글꼴/Pretendard 라이선스.txt".to_string())); assert!(pdf.is_file());
        assert!(l.iter().any(|f| f.contains("프로젝트1")));
        let mut doc = doc; doc["통합정보"]["묶음"] = json!([{"종류": "프로젝트", "연번": "01", "상태": "빼기"}]);
        let fr = From { dir: &dir, src: &src, old: &old, up: None };
        let q = make(&doc, &fr, &out, &Opt::default(), &Job::default()).unwrap().0; assert!(!tree(&q).iter().any(|f| f.contains("프로젝트1") || f.contains("평면")));
        let q = make(&doc, &fr, &out, &Opt { doc: true, ..Default::default() }, &Job::default()).unwrap().0; assert!(tree(&q).iter().any(|f| f.contains("프로젝트1_견본 도서관 (뺀 묶음)/")));
        assert!(!l.iter().filter(|f| f.ends_with(".txt")).any(|f| std::fs::read_to_string(p.join(f)).unwrap().contains("숨긴 글")));
    }
    #[test]
    fn finds_similar_origin_and_uploaded() {
        let (k, dir, src, out, mut doc) = setup("c");
        let up = k.0.join("올림"); std::fs::create_dir_all(&up).unwrap();
        image::open(src.join("02-다른/단면.png")).unwrap().resize_exact(200, 150, image::imageops::FilterType::Triangle).save(up.join("n9.png")).unwrap();
        doc["배치표"]["쪽"][1]["블록"][2]["그림"] = json!({"파일": "추가그림/n9.png", "추가": true});
        std::fs::create_dir_all(up.join(n::SMART)).unwrap(); std::fs::write(up.join(n::SMART).join("도형.svg"), b"<svg/>").unwrap();
        let old = |_: &str| None;
        let (p, v) = make(&doc, &From { dir: &dir, src: &src, old: &old, up: Some(up) }, &out, &Opt { name: "a".into(), smart: true, ..Default::default() }, &Job::default()).unwrap();
        assert!(v["빠짐"].as_array().unwrap().is_empty());
        let l = tree(&p).join("\n"); assert!(l.contains("n9.png") && l.contains("4_스마트 오브젝트/도형.svg") && l.contains("단면.png"), "{}", l);
        assert!(std::fs::read_to_string(p.join("목록.csv")).unwrap().contains("비슷한 원본"));
    }
    #[test]
    fn stops_clean_and_never_into_source() {
        let (_k, dir, src, out, doc) = setup("d");
        let old = |_: &str| None;
        let fr = From { dir: &dir, src: &src, old: &old, up: None };
        let j = Job::default(); j.stop.store(true, SeqCst);
        assert_eq!(make(&doc, &fr, &out, &Opt::default(), &j).err().unwrap().0, 499); assert!(tree(&out).is_empty() && std::fs::read_dir(&out).unwrap().count() == 0);
        assert_eq!(make(&doc, &fr, &src.join("01-견본"), &Opt::default(), &Job::default()).err().unwrap().0, 400);
        // 옆에서 쓰던 폴더는 그대로 두고 새 이름으로
        std::fs::create_dir(out.join("_만드는 중")).unwrap();
        let a = make(&doc, &fr, &out, &Opt::default(), &Job::default()).unwrap().0; let b = make(&doc, &fr, &out, &Opt::default(), &Job::default()).unwrap().0;
        assert_ne!(a, b); assert!(out.join("_만드는 중").is_dir()); assert_eq!(std::fs::read_dir(&out).unwrap().count(), 3);
    }
}
