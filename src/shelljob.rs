//! 탐색기 우클릭 → 화면을 켜지 않고 도는 일: `PAS_포트폴리오.exe --do pdf|join "<파일>"` (여러 파일을 주어도 됨)
//! 탐색기는 여러 개를 고르면 파일마다 프로그램을 하나씩 켬 → 표를 적어 놓고, 먼저 잠금을 잡은 하나가 잠깐 모아 한 번에 처리함
//! 원본은 읽기만. 결과는 원본 옆에 새 이름으로 (있는 파일을 덮지 않음)
use crate::{cdp::Cdp, fsname, inst, pdfjoin, winsys};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

const PIC: [&str; 9] = [".jpg", ".jpeg", ".png", ".webp", ".bmp", ".gif", ".tif", ".tiff", ".jfif"];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What { Pdf, Join }
impl What {
    pub fn of(s: &str) -> Option<What> { match s { "pdf" => Some(What::Pdf), "join" => Some(What::Join), _ => None } }
    fn name(self) -> &'static str { match self { What::Pdf => "pdf", What::Join => "join" } }
}

// ───────────────────────── 모으기 ─────────────────────────
/// 표를 적고 차례를 봄. Some = 내가 맡음(잠금 + 모인 파일), None = 먼저 켜진 것이 맡음
pub struct Turn { dir: PathBuf, lock: fs::File }
pub fn leave_note(dir: &Path, files: &[PathBuf]) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let t = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let l: Vec<String> = files.iter().map(|p| p.to_string_lossy().to_string()).collect();
    inst::write_atomic(&dir.join(format!("{:030}_{}.표", t, std::process::id())), json!(l).to_string().as_bytes())
}
pub fn my_turn(dir: &Path) -> Option<Turn> {
    let f = fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("맡음.lock")).ok()?;
    f.try_lock().ok()?;
    Some(Turn { dir: dir.into(), lock: f })
}
impl Turn {
    fn notes(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = fs::read_dir(&self.dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "표").unwrap_or(false)).collect();
        // 지난번에 멈춰 남은 표는 하지 않음 (한 시간)
        v.retain(|p| { let old = fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|e| e > Duration::from_secs(3600)).unwrap_or(false); if old { let _ = fs::remove_file(p); } !old });
        v
    }
    /// 새 표가 quiet 동안 안 들어올 때까지 (아무리 길어도 max) 기다렸다가 모두 가져옴. 같은 파일은 한 번만, 이름 차례로
    pub fn collect(&self, quiet: Duration, max: Duration) -> Vec<PathBuf> {
        let (t0, mut last, mut n) = (Instant::now(), Instant::now(), self.notes().len());
        if n == 0 { return vec![]; }
        while last.elapsed() < quiet && t0.elapsed() < max {
            std::thread::sleep(Duration::from_millis(50));
            let k = self.notes().len();
            if k != n { n = k; last = Instant::now(); }
        }
        let mut out: Vec<PathBuf> = vec![];
        for p in self.notes() {
            let l: Vec<String> = fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            let _ = fs::remove_file(&p);
            for f in l { let f = PathBuf::from(f); if !out.contains(&f) { out.push(f); } }
        }
        out.sort_by(|a, b| fsname::natural(&a.to_string_lossy(), &b.to_string_lossy()));
        out
    }
    pub fn done(self) { let _ = self.lock.unlock(); }
}

// ───────────────────────── 바꾸기 ─────────────────────────
struct TmpDir(PathBuf);
impl Drop for TmpDir { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
/// 브라우저는 처음 쓸 때 한 번만 켜서 끝까지 씀
struct Maker { web: Option<Cdp>, tmp: TmpDir, notes: Vec<String> }
impl Maker {
    fn new() -> Result<Maker, String> {
        let d = std::env::temp_dir().join(format!("pas_do_{}_{}", std::process::id(), SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
        fs::create_dir_all(&d).map_err(|e| fsname::why(&e, &d))?;
        Ok(Maker { web: None, tmp: TmpDir(d), notes: vec![] })
    }
    fn web(&mut self) -> Result<&mut Cdp, String> {
        if self.web.is_none() {
            let (b, _) = crate::export::find_browser("auto").ok_or("Edge나 Chrome을 찾지 못해 PDF로 바꿀 수 없습니다. 둘 가운데 하나를 설치한 뒤 다시 해 주세요")?;
            let mut c = Cdp::launch(&b)?;
            // 알림 창 · 인쇄 창을 띄우는 문서에서 멈추지 않게
            let _ = c.call("Page.addScriptToEvaluateOnNewDocument", json!({"source": "window.alert=()=>{};window.confirm=()=>false;window.prompt=()=>null;window.print=()=>{};"}), true);
            self.web = Some(c);
        }
        self.web.as_mut().ok_or_else(|| "브라우저를 켜지 못했습니다".into())
    }
    fn pdf(&mut self, p: &Path) -> Result<Vec<u8>, String> {
        // 없는 파일 · 잠긴 파일을 먼저 알아봄
        let mut f = fs::File::open(p).map_err(|e| fsname::why(&e, p))?;
        std::io::Read::read(&mut f, &mut [0u8; 1]).map_err(|e| fsname::why(&e, p))?;
        drop(f);
        if fsname::has_ext(p, &[".pdf"]) { return fs::read(p).map_err(|e| fsname::why(&e, p)); }
        if fsname::has_ext(p, &[".html", ".htm"]) { return self.html(p); }
        if fsname::has_ext(p, &[".json", ".folc"]) { return self.doc(p); }
        if fsname::has_ext(p, &PIC) { return self.pic(p); }
        Err(format!("「{}」은 PDF로 바꿀 수 있는 파일이 아닙니다 (HTML · PAS 문서 · 그림 · PDF)", name(p)))
    }
    fn html(&mut self, p: &Path) -> Result<Vec<u8>, String> {
        let b = fs::read(p).map_err(|e| fsname::why(&e, p))?;
        let t = String::from_utf8_lossy(&b);
        let (sian, page) = (t.contains("id=\"planjson\""), t.contains("@page"));
        if sian { return self.sian(p, crate::export::sheet_mm_from_html(p)); }
        let n = name(p);
        let url = crate::export::file_url(p);
        let c = self.web()?;
        load(c, &url)?;
        // 종이 크기 · 여백을 정해 둔 문서는 그대로, 없으면 A4에 1cm 여백
        let m = if page { 0.0 } else { 10.0 };
        let r = paper(c, (210.0, 297.0), m)?;
        let miss = lost(c);
        if miss > 0 { self.notes.push(format!("「{}」: 그림 {}장을 찾지 못해 비어 있습니다", n, miss)); }
        Ok(r)
    }
    /// PAS 시안 HTML: 인쇄 모드로
    fn sian(&mut self, p: &Path, mm: (f64, f64)) -> Result<Vec<u8>, String> {
        let url = format!("{}#print=all", crate::export::file_url(p));
        let c = self.web()?;
        if !c.open(&url, Duration::from_secs(90))? { c.show_sheets("all"); }
        c.pdf(mm.0, mm.1)
    }
    fn doc(&mut self, p: &Path) -> Result<Vec<u8>, String> {
        let v = crate::sian_build::read_json(p).map_err(|_| format!("「{}」을 읽지 못했습니다 (깨졌거나 PAS 문서가 아님)", name(p)))?;
        if v.get("PAS문서").is_none() && !v["쪽"].is_array() { return Err(format!("「{}」은 PAS 문서가 아닙니다", name(p))); }
        drop(v);
        let r = crate::web::Root::above(p).or_else(|| crate::web::Root::find(None, crate::web::remembered_root())).ok_or("포트폴리오 폴더를 찾지 못했습니다. PAS를 한 번 켠 뒤 다시 해 주세요")?;
        let out = self.tmp.0.join("시안");
        let o = crate::sian_build::build(&r.src, &r.work, &out, &p.to_string_lossy(), "", None).map_err(|e| format!("「{}」을 펼치지 못했습니다: {}", name(p), e))?;
        let mm = crate::export::sheet_mm_from_html(&o.html);
        self.sian(&o.html, mm)
    }
    /// 그림 한 장 → A4 한 장 (가로 · 세로는 그림에 맞춤, 사진에 적힌 방향대로)
    fn pic(&mut self, p: &Path) -> Result<Vec<u8>, String> {
        let mut src = p.to_path_buf();
        if fsname::has_ext(p, &[".tif", ".tiff"]) {
            // 브라우저가 못 여는 꼴은 PNG로 바꿔서
            src = self.tmp.0.join("그림.png");
            image::ImageReader::open(p).map_err(|e| fsname::why(&e, p))?.with_guessed_format().map_err(|e| fsname::why(&e, p))?.decode().map_err(|_| format!("「{}」 그림을 읽지 못했습니다", name(p)))?.save(&src).map_err(|_| format!("「{}」 그림을 바꾸지 못했습니다", name(p)))?;
        }
        let page = self.tmp.0.join("그림.html");
        fs::write(&page, pic_page(&crate::export::file_url(&src))).map_err(|e| fsname::why(&e, &page))?;
        let url = crate::export::file_url(&page);
        let c = self.web()?;
        load(c, &url)?;
        if lost(c) > 0 { return Err(format!("「{}」 그림을 읽지 못했습니다", name(p))); }
        paper(c, (210.0, 297.0), 0.0)
    }
}
fn pic_page(url: &str) -> String {
    format!(r#"<!doctype html><meta charset="utf-8"><style id="p">@page{{size:210mm 297mm;margin:0}}</style><style>html,body{{margin:0}}img{{display:block;width:100vw;height:100vh;object-fit:contain}}@media print{{img{{width:210mm;height:296.9mm}}body.w img{{width:297mm;height:209.9mm}}}}</style><body><img src="{}"><script>const i=document.images[0],go=()=>{{if(i.naturalWidth>i.naturalHeight){{document.body.className='w';document.getElementById('p').textContent='@page{{size:297mm 210mm;margin:0}}'}}window.__printReady=true}};i.decode().then(go,go)</script>"#, url.replace('"', "%22"))
}
/// 문서를 열고 글꼴 · 그림이 다 들어올 때까지 (늦게 그리는 문서를 위해 잠깐 더)
fn load(c: &mut Cdp, url: &str) -> Result<(), String> {
    c.call("Page.navigate", json!({"url": "about:blank"}), true)?;
    let r = c.call("Page.navigate", json!({"url": url}), true)?;
    if let Some(e) = r["errorText"].as_str() { return Err(format!("브라우저가 파일을 열지 못했습니다 ({})", e)); }
    let t0 = Instant::now();
    let mut calm: Option<Instant> = None;
    // 화면에 보일 때만 읽는 그림도 읽게
    loop {
        let s = c.eval("JSON.stringify([location.href.startsWith('file:')&&document.readyState==='complete',window.__printReady===true,(document.querySelectorAll('img[loading=lazy]').forEach(i=>i.loading='eager'),[...document.images].every(i=>i.complete))&&document.fonts.status==='loaded'])");
        let s: Value = serde_json::from_str(s.as_str().unwrap_or("[]")).unwrap_or(Value::Null);
        if s[0] == true && s[1] == true { return Ok(()); }
        if s[0] == true && s[2] == true { if calm.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(1000) { return Ok(()); } } else { calm = None; }
        if t0.elapsed() > Duration::from_secs(60) { return Ok(()); } // 끝없이 읽는 문서: 지금 보이는 대로
        std::thread::sleep(Duration::from_millis(100));
    }
}
fn lost(c: &mut Cdp) -> u64 { c.eval("[...document.images].filter(i=>i.getAttribute('src')&&i.complete&&!i.naturalWidth).length").as_u64().unwrap_or(0) }
fn paper(c: &mut Cdp, mm: (f64, f64), margin: f64) -> Result<Vec<u8>, String> {
    let i = |v: f64| v / 25.4;
    let r = c.call("Page.printToPDF", json!({"printBackground": true, "preferCSSPageSize": true, "displayHeaderFooter": false, "paperWidth": i(mm.0), "paperHeight": i(mm.1), "marginTop": i(margin), "marginBottom": i(margin), "marginLeft": i(margin), "marginRight": i(margin)}), true)?;
    pas_core::b64::decode(r["data"].as_str().ok_or("PDF 자료가 없습니다")?)
}
fn name(p: &Path) -> String { p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default() }

/// 한 일: 만든 파일들 · 못 한 것들 · 알릴 것
#[derive(Default, Debug)]
pub struct Did { pub made: Vec<PathBuf>, pub bad: Vec<String>, pub notes: Vec<String>, pub pages: usize }
pub fn work(what: What, files: &[PathBuf], say: &mut dyn FnMut(usize, usize)) -> Did {
    let mut d = Did::default();
    let mut m = match Maker::new() { Ok(m) => m, Err(e) => { d.bad.push(e); return d; } };
    let near = |p: &Path| p.parent().map(|x| x.to_path_buf()).unwrap_or_default();
    let save = |p: &Path, stem: &str, b: &[u8]| fsname::write_new(&near(p), stem, "pdf", b).map_err(|e| format!("PDF를 저장하지 못했습니다. {}", fsname::why(&e, &near(p))));
    let mut parts: Vec<(String, Vec<u8>)> = vec![];
    for (i, p) in files.iter().enumerate() {
        say(i + 1, files.len());
        // 이미 PDF인 것은 합칠 때만
        let r = if what == What::Pdf && fsname::has_ext(p, &[".pdf"]) { Err(format!("「{}」은 이미 PDF입니다", name(p))) } else { m.pdf(p) };
        let r = match r { Err(e) if m.web.as_mut().map(|c| c.eval("1") != 1).unwrap_or(false) => { m.web = None; Err(e) } r => r }; // 브라우저가 멈췄으면 다음 파일은 새로
        match (what, r) {
            (_, Err(e)) => { d.bad.push(e); if what == What::Join { break; } }
            (What::Pdf, Ok(b)) => match save(p, &fsname::stem(p), &b) { Ok(o) => d.made.push(o), Err(e) => d.bad.push(e) },
            (What::Join, Ok(b)) => parts.push((fsname::stem(p), b)),
        }
    }
    d.notes = std::mem::take(&mut m.notes);
    drop(m);
    // 하나라도 빠지면 합친 파일을 만들지 않음 (빠진 줄 모르고 내지 않게)
    if what == What::Join && d.bad.is_empty() {
        if let Some(first) = files.first() {
            let one = parts.len() == 1 && !fsname::has_ext(first, &[".pdf"]);
            let stem = if one { fsname::stem(first) } else { format!("{}_합침", fsname::stem(first)) };
            let r = if one { parts.pop().map(|x| (x.1, 0)).ok_or_else(|| "합칠 파일이 없습니다".to_string()) } else if parts.len() < 2 { Err("PDF를 합치려면 두 개 이상 골라 주세요".to_string()) } else { pdfjoin::join(&parts) };
            match r.and_then(|(b, n)| save(first, &stem, &b).map(|p| (p, n))) { Ok((p, n)) => { d.made.push(p); d.pages = n; } Err(e) => d.bad.push(e) }
        }
    }
    d
}

/// 알림 글: (제목, 본문, 못 한 것이 있는가)
pub fn tell(what: What, n: usize, d: &Did) -> (String, String, bool) {
    let mut s = String::new();
    if let Some(p) = d.made.first() {
        if d.made.len() == 1 { s = format!("{}{}", name(p), if d.pages > 0 { format!(" · {}페이지", d.pages) } else { String::new() }); } else { s = format!("PDF {}개를 원본 옆에 만들었습니다", d.made.len()); }
    }
    for x in &d.notes { s += &format!("\n{}", x); }
    if d.bad.is_empty() { return (if what == What::Join && n > 1 { "PDF 하나로 합쳤습니다" } else { "PDF로 저장했습니다" }.into(), s, false); }
    let head = if what == What::Join { "합치지 못해 PDF를 만들지 않았습니다. 원본은 그대로입니다.".to_string() } else if d.made.is_empty() { "PDF로 바꾸지 못했습니다. 원본은 그대로입니다.".to_string() } else { format!("{}개 가운데 {}개를 바꾸지 못했습니다.", n, d.bad.len()) };
    let mut l: Vec<String> = d.bad.iter().take(8).map(|b| format!("· {}", b)).collect();
    if d.bad.len() > 8 { l.push(format!("· 그 밖에 {}개", d.bad.len() - 8)); }
    ("PDF 만들기".into(), format!("{}\n\n{}{}", head, l.join("\n"), if d.made.is_empty() { String::new() } else { format!("\n\n만든 것: {}", s) }), true)
}

/// 실행 파일의 --do 갈래. 돌려줌 = 끝낼 때의 번호
pub fn run(what: What, files: Vec<PathBuf>) -> i32 {
    let home = crate::web::pas_home();
    let _ = fs::create_dir_all(&home);
    let log = home.join("우클릭_기록.txt");
    if fs::metadata(&log).map(|m| m.len() > 512 * 1024).unwrap_or(false) { let _ = fs::rename(&log, home.join("우클릭_기록_지난.txt")); }
    winsys::drop_console(Some(&log));
    let cwd = std::env::current_dir().unwrap_or_default();
    let files: Vec<PathBuf> = files.into_iter().map(|f| if f.is_absolute() { f } else { cwd.join(f) }).collect();
    if files.is_empty() { winsys::say("PAS", "바꿀 파일을 받지 못했습니다.", true); return 2; }
    let dir = home.join("모으기").join(what.name());
    if let Err(e) = leave_note(&dir, &files) { winsys::say("PAS", &fsname::why(&e, &dir), true); return 1; }
    let mut code = 0;
    // 내가 마지막으로 살펴본 뒤 들어온 표가 남지 않게, 잠금을 놓은 다음 한 번 더 봄
    loop {
        let Some(t) = my_turn(&dir) else { break };
        let l = t.collect(Duration::from_millis(1200), Duration::from_secs(20));
        if l.is_empty() { t.done(); break; }
        code = one(what, &l);
        t.done();
    }
    code
}
fn one(what: What, l: &[PathBuf]) -> i32 {
    let mut tray = winsys::Tray::new("PAS: PDF 만드는 중");
    let mut said = Instant::now();
    let big = l.len();
    if let Some(t) = tray.as_mut() { t.show("PDF 만드는 중", &if big == 1 { l.first().map(|p| name(p)).unwrap_or_default() } else { format!("파일 {}개", big) }); }
    let d = work(what, l, &mut |i, n| if said.elapsed() > Duration::from_secs(15) { said = Instant::now(); if let Some(t) = tray.as_mut() { t.show("PDF 만드는 중", &format!("{} / {}", i, n)); } });
    let (title, text, bad) = tell(what, big, &d);
    crate::winsys::note(&format!("{} {} {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), title, text.replace('\n', " ")));
    if let Some(p) = d.made.last() { if let Err(e) = winsys::reveal(p) { crate::winsys::note(&format!("  폴더를 열지 못했습니다: {}", e)); } }
    if bad { drop(tray); winsys::say(&title, &text, true); return 1; }
    // 알림은 프로그램이 끝나면 함께 사라지므로 잠깐 기다림
    if let Some(mut t) = tray { t.show(&title, &text); if cfg!(windows) { std::thread::sleep(Duration::from_secs(5)); } }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("pas_do_t_{}_{}", n, std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d }
    #[test]
    fn many_processes_become_one_job() {
        let d = tmp("모음");
        // 탐색기처럼 조금씩 늦게, 뒤섞인 차례로 12개
        let hs: Vec<_> = (0..12).map(|i| { let d = d.clone(); std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(((i * 7) % 12) as u64 * 25));
            leave_note(&d, &[PathBuf::from(format!("/a/{}장.html", i + 1))]).unwrap();
            let mut got = vec![];
            loop { let Some(t) = my_turn(&d) else { break }; let l = t.collect(Duration::from_millis(400), Duration::from_secs(5)); t.done(); if l.is_empty() { break; } got.push(l); }
            got
        }) }).collect();
        let all: Vec<Vec<PathBuf>> = hs.into_iter().flat_map(|h| h.join().unwrap()).collect();
        assert_eq!(all.len(), 1, "{:?}", all);
        let want: Vec<PathBuf> = (1..=12).map(|i| PathBuf::from(format!("/a/{}장.html", i))).collect();
        assert_eq!(all[0], want, "이름 차례");
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn nothing_waiting_is_quick() {
        let d = tmp("빔"); let t0 = Instant::now();
        let t = my_turn(&d).unwrap(); assert!(my_turn(&d).is_none()); assert!(t.collect(Duration::from_secs(5), Duration::from_secs(5)).is_empty()); assert!(t0.elapsed() < Duration::from_secs(1));
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn failed_join_makes_nothing() {
        let d = tmp("실패"); fs::write(d.join("1.pdf"), "x").unwrap();
        let r = work(What::Join, &[d.join("1.pdf"), d.join("없음.html")], &mut |_, _| {});
        assert!(r.made.is_empty() && r.bad.len() == 1 && r.bad[0].contains("찾지 못했습니다"), "{:?}", r);
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
        let (_, s, bad) = tell(What::Join, 2, &r); assert!(bad && s.contains("만들지 않았습니다"));
        assert!(work(What::Pdf, &[d.join("1.pdf")], &mut |_, _| {}).bad[0].contains("이미 PDF"));
        let _ = fs::remove_dir_all(d);
    }
}
