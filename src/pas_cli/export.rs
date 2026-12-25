//! 출력 — 시안 HTML을 인쇄 모드(`#print=…`)로 열어 Edge(없으면 Chrome)를 화면 없이 돌려 PDF로 뽑고,
//! hayro로 PDF 쪽을 그림으로 다시 그려 같은 쪽 화면 캡처와 비교한다(「출력 점검」). pdfcraft-cli가 있으면 그 점검도.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn env_dir(k: &str) -> Option<PathBuf> { std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from) }
/// 임시 파일 꼬리 (같은 때 여러 일이 돌아도 겹치지 않게)
fn tag() -> String { format!("{}_{}", std::process::id(), rand_seed()) }

/// 브라우저 찾기 — engine: auto|edge|chrome. PAS_BROWSER 가 있으면 그것
pub fn find_browser(engine: &str) -> Option<(PathBuf, &'static str)> {
    if let Some(p) = env_dir("PAS_BROWSER").filter(|p| p.exists()) { return Some((p, "지정")); }
    let edge = || -> Option<PathBuf> {
        if cfg!(windows) {
            let mut c = vec![];
            for k in ["ProgramFiles(x86)", "ProgramFiles", "ProgramW6432"] { if let Some(d) = env_dir(k) { c.push(d.join("Microsoft\\Edge\\Application\\msedge.exe")); } }
            c.push(PathBuf::from("C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe"));
            c.push(PathBuf::from("C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe"));
            c.push(env_dir("LOCALAPPDATA").unwrap_or_default().join("Microsoft\\Edge\\Application\\msedge.exe"));
            c.into_iter().find(|p| p.exists()).or_else(|| reg_app_path("msedge.exe"))
        } else { which(&["microsoft-edge", "microsoft-edge-stable", "msedge"]) }
    };
    let chrome = || -> Option<PathBuf> {
        if cfg!(windows) {
            let mut c = vec![];
            for k in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] { if let Some(d) = env_dir(k) { c.push(d.join("Google\\Chrome\\Application\\chrome.exe")); } }
            c.into_iter().find(|p| p.exists()).or_else(|| reg_app_path("chrome.exe"))
        } else { which(&["google-chrome", "google-chrome-stable", "chromium", "chromium-browser"]) }
    };
    match engine {
        "edge" => edge().map(|p| (p, "edge")),
        "chrome" => chrome().map(|p| (p, "chrome")),
        _ => edge().map(|p| (p, "edge")).or_else(|| chrome().map(|p| (p, "chrome"))),
    }
}
fn reg_app_path(exe: &str) -> Option<PathBuf> {
    for root in ["HKLM", "HKCU"] {
        let o = hidden(Command::new("reg").args(["query", &format!("{}\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{}", root, exe), "/ve"])).output().ok()?;
        let t = String::from_utf8_lossy(&o.stdout).to_string();
        if let Some(l) = t.lines().find(|l| l.contains("REG_SZ")) { let p = PathBuf::from(l.split("REG_SZ").nth(1)?.trim().trim_matches('"')); if p.exists() { return Some(p); } }
    }
    None
}
pub fn which(names: &[&str]) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for d in std::env::split_paths(&path) { for n in names {
        for c in [d.join(n), d.join(format!("{}.exe", n))] { if c.is_file() { return Some(c); } }
    } }
    None
}
/// 윈도우에서 검은 창이 뜨지 않게
pub fn hidden(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x08000000); }
    c
}

/// 파일 경로 → file:/// 주소
pub fn file_url(p: &Path) -> String {
    let abs = std::fs::canonicalize(p).unwrap_or(p.to_path_buf());
    let mut s = abs.to_string_lossy().replace('\\', "/");
    if let Some(x) = s.strip_prefix("//?/") { s = x.to_string(); }
    let mut o = String::from("file://");
    if !s.starts_with('/') { o.push('/'); }
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~:".contains(&b) { o.push(b as char); } else { o.push_str(&format!("%{:02X}", b)); }
    }
    o
}
pub fn frag(range: &str) -> String {
    let mut o = String::new();
    for b in range.bytes() { if b.is_ascii_alphanumeric() || b":-_.".contains(&b) { o.push(b as char); } else { o.push_str(&format!("%{:02X}", b)); } }
    o
}

/// 브라우저를 화면 없이 한 번 돌림 (시간 넘으면 멈춤). 돌려줌: 표준 출력
fn run_browser(browser: &Path, extra: &[String], url: &str, budget_ms: u64, timeout: Duration) -> Result<String, String> {
    let prof = std::env::temp_dir().join(format!("pas_browser_{}_{}", std::process::id(), Instant::now().elapsed().as_nanos() ^ rand_seed()));
    let mut args: Vec<String> = vec!["--headless".into(), "--disable-gpu".into(), "--no-first-run".into(), "--no-default-browser-check".into(), "--disable-extensions".into(),
        "--hide-scrollbars".into(), "--mute-audio".into(), "--allow-file-access-from-files".into(), format!("--user-data-dir={}", prof.display()), format!("--timeout={}", budget_ms), // 가상 시간(--virtual-time-budget)은 그림(blob) 읽기를 멈춰 그림이 빠짐 → 실제 시간으로 기다림
        "--run-all-compositor-stages-before-draw".into()];
    if !cfg!(windows) { args.push("--no-sandbox".into()); }
    args.extend(extra.iter().cloned());
    args.push(url.into());
    let mut child = hidden(Command::new(browser).args(&args).stdout(Stdio::piped()).stderr(Stdio::null())).spawn().map_err(|e| format!("{}: 실행하지 못했습니다 ({})", browser.display(), e))?;
    let mut out = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || { let mut s = String::new(); let _ = std::io::Read::read_to_string(&mut out, &mut s); s });
    let t0 = Instant::now();
    loop {
        if let Ok(Some(_)) = child.try_wait() { break; }
        if crate::cdp::stopped() { let _ = child.kill(); let _ = child.wait(); let _ = std::fs::remove_dir_all(&prof); return Err(crate::cdp::STOPPED.into()); }
        if t0.elapsed() > timeout { let _ = child.kill(); let _ = child.wait(); let _ = std::fs::remove_dir_all(&prof); return Err(format!("브라우저가 {}초 안에 끝나지 않아 멈췄습니다", timeout.as_secs())); }
        std::thread::sleep(Duration::from_millis(100));
    }
    let s = reader.join().unwrap_or_default();
    let _ = std::fs::remove_dir_all(&prof);
    Ok(s)
}
fn rand_seed() -> u128 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0) }

/// 인쇄 모드가 다 그려졌는지 (몸의 data-prt-ready, 예전 시안은 제목 끝 「[준비됨]」)
pub fn print_ready(browser: &Path, html: &Path, range: &str, budget: u64) -> bool {
    let url = format!("{}#print={}", file_url(html), frag(range));
    run_browser(browser, &["--dump-dom".into()], &url, budget, Duration::from_secs(240)).map(|dom| {
        let t = dom.split("<title>").nth(1).and_then(|x| x.split("</title>").next()).unwrap_or("");
        t.contains("[준비됨]") || dom.contains("data-prt-ready=")
    }).unwrap_or(false)
}
pub fn print_pdf(browser: &Path, html: &Path, range: &str, pdf: &Path, budget: u64) -> Result<(), String> {
    if let Some(d) = pdf.parent() { let _ = std::fs::create_dir_all(d); }
    let url = format!("{}#print={}", file_url(html), frag(range));
    let _ = std::fs::remove_file(pdf);
    run_browser(browser, &["--no-pdf-header-footer".into(), "--print-to-pdf-no-header".into(), format!("--print-to-pdf={}", pdf.display())], &url, budget, Duration::from_secs(300))?;
    if !pdf.exists() { return Err("PDF가 만들어지지 않았습니다 (브라우저가 인쇄하지 못함)".into()); }
    Ok(())
}
/// 화면 캡처 한 장 — range 쪽만 보이는 인쇄 모드를 판 크기 창으로
pub fn screenshot(browser: &Path, html: &Path, range: &str, w: u32, h: u32, png: &Path, budget: u64) -> Result<(), String> {
    if let Some(d) = png.parent() { let _ = std::fs::create_dir_all(d); }
    let url = format!("{}#print={}", file_url(html), frag(range));
    let _ = std::fs::remove_file(png);
    run_browser(browser, &[format!("--screenshot={}", png.display()), format!("--window-size={},{}", w, h)], &url, budget, Duration::from_secs(240))?;
    if !png.exists() { return Err("화면 캡처가 만들어지지 않았습니다".into()); }
    Ok(())
}

fn to_jpg(png: &[u8]) -> Result<Vec<u8>, String> {
    let im = image::load_from_memory(png).map_err(|e| e.to_string())?.to_rgb8();
    let mut o = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut o, 90).encode_image(&im).map_err(|e| e.to_string())?;
    Ok(o)
}
/// pdfcraft-cli 찾기 (PAS_PDFCRAFT 또는 PATH)
pub fn find_pdfcraft() -> Option<PathBuf> { env_dir("PAS_PDFCRAFT").filter(|p| p.is_file()).or_else(|| which(&["pdfcraft-cli"])) }
pub fn pdfcraft_check(pdf: &Path) -> Option<Value> {
    let exe = find_pdfcraft()?;
    let o = hidden(Command::new(&exe).arg("check").arg(pdf)).output();
    Some(match o {
        Ok(o) => {
            let out = String::from_utf8_lossy(&o.stdout).to_string();
            let lines: Vec<Value> = out.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
            json!({"프로그램": exe, "성공": o.status.success(), "결과": if lines.is_empty() { json!(out.trim()) } else { Value::Array(lines) }, "오류": String::from_utf8_lossy(&o.stderr).trim().chars().take(2000).collect::<String>()})
        }
        Err(e) => json!({"프로그램": exe, "성공": false, "오류": e.to_string()}),
    })
}

/// 시안 HTML 안의 배치표에서 판 크기(mm)
pub fn sheet_mm_from_html(html: &Path) -> (f64, f64) {
    let t = std::fs::read_to_string(html).unwrap_or_default();
    let j = t.split("id=\"planjson\">").nth(1).and_then(|x| x.split("</script>").next()).and_then(|x| serde_json::from_str::<Value>(&x.replace("<\\/", "</")).ok());
    j.map(|v| (v["판"]["w"].as_f64().unwrap_or(297.0), v["판"]["h"].as_f64().unwrap_or(210.0))).unwrap_or((297.0, 210.0))
}

pub struct Job { pub html: PathBuf, pub range: String, pub pdf: Option<PathBuf>, pub png: Option<PathBuf>, pub engine: String, pub compare: bool, pub dpi: f64,
    /// 비교할 쪽번호(1부터) — 문서를 알면 범위에 맞게, 모르면 PDF 쪽 차례대로
    pub pages: Option<Vec<usize>>, pub sheet_mm: (f64, f64),
    /// 쪽 그림을 PNG 대신 JPG로
    pub jpg: bool,
    /// 브라우저가 그릴 때까지 기다리는 시간(ms)
    pub wait_ms: u64,
    /// PDF에 적을 문서 이름 (비면 파일 이름)
    pub title: String }

/// 쪽 하나 그림 (1부터) — 인쇄 모드가 있으면 그 쪽만 띄워 찍고, 없으면 통째로 PDF로 뽑아 그 쪽을 그림으로
pub fn page_png(html: &Path, page: usize, sheet_mm: (f64, f64), wait_ms: u64) -> Result<Vec<u8>, String> {
    let (browser, _) = find_browser("auto").ok_or("Edge도 Chrome도 찾지 못해 그림을 만들 수 없습니다")?;
    let mut c = crate::cdp::Cdp::launch(&browser)?;
    let ready = c.open(&format!("{}#print=page:{}", file_url(html), page), Duration::from_millis(wait_ms))?;
    let (w, h) = px(sheet_mm);
    if ready { return c.shot(w, h); }
    c.show_sheets(&format!("page:{}", page));
    let pdf = c.pdf(sheet_mm.0, sheet_mm.1)?;
    let tmp = std::env::temp_dir().join(format!("pas_쪽_{}_{}.pdf", tag(), page));
    std::fs::write(&tmp, pdf).map_err(|e| e.to_string())?;
    let r = crate::pdfr::render_png(&tmp, 1, 96.0);
    let _ = std::fs::remove_file(&tmp);
    r
}
fn px(mm: (f64, f64)) -> (u32, u32) { (((mm.0 / 25.4) * 96.0).round() as u32, ((mm.1 / 25.4) * 96.0).round() as u32) }

struct TmpDir(PathBuf);
impl Drop for TmpDir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

/// 출력 한 번 — 보고(JSON)를 돌려줌
pub fn export(job: &Job) -> Result<Value, String> {
    let (browser, kind) = find_browser(&job.engine).ok_or("Edge도 Chrome도 찾지 못했습니다 (윈도우에는 Edge가 기본으로 있습니다. 다른 곳에 있으면 PAS_BROWSER 에 경로를 넣어 주세요)")?;
    let budget = job.wait_ms;
    let mut notes = vec![];
    let tmp = std::env::temp_dir().join(format!("pas_out_{}", tag()));
    let _ = std::fs::create_dir_all(&tmp);
    let _clean = TmpDir(tmp.clone());
    let pdf = job.pdf.clone().unwrap_or(tmp.join("출력.pdf"));
    if let Some(d) = pdf.parent() { let _ = std::fs::create_dir_all(d); }
    // 1) 개발자 도구 통로로 (준비될 때까지 기다림 · 같은 창으로 쪽마다 캡처)
    crate::cdp::step("페이지를 그리는 중", 0, 0)?;
    let mut cdp = crate::cdp::Cdp::launch(&browser);
    let mut ready = false;
    let mut via = "통로";
    let url = format!("{}#print={}", file_url(&job.html), frag(&job.range));
    let mut shown: Option<Vec<usize>> = None;
    let printed = match cdp.as_mut() {
        Ok(c) => c.open(&url, Duration::from_millis(budget.max(30_000)))
            .and_then(|r| {
                ready = r;
                if !r { c.show_sheets(&job.range); }
                // 인쇄 모드가 실제로 뽑는 쪽(뺀 묶음 · 바뀐 묶음 차례 반영) — 화면 비교를 같은 쪽끼리 하려고
                if r { if let Some(a) = c.eval("JSON.stringify([...document.querySelectorAll('.pwrap:not(.prtoff) .sheet[data-p]')].map(s => +s.dataset.p + 1))").as_str().and_then(|t| serde_json::from_str::<Vec<usize>>(t).ok()) { if !a.is_empty() { shown = Some(a); } } }
                // v2.6.27 읽은 그대로 PAS가 PDF를 씀. 안 되면(또는 --엔진 edge · chrome이면) 브라우저가 씀
                if r && !matches!(job.engine.as_str(), "edge" | "chrome") {
                    let title = if job.title.is_empty() { job.html.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default() } else { job.title.clone() };
                    let own = crate::interop::scene_in(c, &title, "pdf").and_then(|s| { let b = crate::interop::pdf::write(&s, &json!({}))?; Ok((crate::interop::pdf::check(b.0, &s, &json!({}))?, b.1)) });
                    if crate::cdp::stopped() { return Err(crate::cdp::STOPPED.into()); }
                    c.open(&url, Duration::from_millis(budget.max(30_000)))?; // 읽느라 바꾼 화면을 처음으로 (비교 · 인쇄에 쓰려고)
                    match own { Ok((b, n)) => { notes.extend(n); via = "직접"; return Ok(b); } Err(e) => notes.push(format!("PDF를 바로 쓰지 못해 브라우저 인쇄로 뽑았습니다 ({})", e)) }
                }
                crate::cdp::step("PDF로 바꾸는 중", 0, 0)?;
                c.pdf(job.sheet_mm.0, job.sheet_mm.1)
            })
            .and_then(|b| std::fs::write(&pdf, b).map_err(|e| e.to_string())),
        Err(e) => Err(e.clone()),
    };
    if let Err(e) = printed {
        if crate::cdp::stopped() { return Err(crate::cdp::STOPPED.into()); }
        if let Some(x) = cdp.as_mut().ok().and_then(|c| c.eval("window.__printError || null").as_str().map(|x| x.to_string())) { return Err(x); }
        // 2) 안 되면 명령줄 인쇄 (--print-to-pdf)
        notes.push(format!("브라우저 통로를 못 써서 명령줄 인쇄로 뽑음 ({})", e));
        cdp = Err(e);
        via = "명령줄";
        ready = print_ready(&browser, &job.html, &job.range, budget);
        print_pdf(&browser, &job.html, &job.range, &pdf, budget)?;
    }
    if !ready { notes.push("시안에 인쇄 모드(#print)가 없거나 준비됐다는 표시가 나오지 않았습니다 — 화면의 인쇄 모양 그대로 뽑았습니다".to_string()); }
    let n = crate::pdfr::page_count(&pdf).map_err(|e| format!("뽑은 PDF를 다시 읽지 못했습니다: {}", e))?;
    let mut rep = json!({"pdf": pdf, "쪽수": n, "엔진": kind, "방법": via, "브라우저": browser, "범위": job.range, "인쇄모드": ready, "쪽비교": [], "확인필요": [], "pdfcraft": null, "png": [], "알림": []});
    // PNG
    if let Some(dir) = &job.png {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let mut list = vec![];
        for i in 1..=n { crate::cdp::step(&format!("페이지 그림 {}/{}", i, n), i, n)?; let b = crate::pdfr::render_png(&pdf, i, job.dpi)?; let (b, ext) = if job.jpg { (to_jpg(&b)?, "jpg") } else { (b, "png") }; let p = dir.join(format!("쪽_{:02}.{}", i, ext)); std::fs::write(&p, b).map_err(|e| e.to_string())?; list.push(json!(p)); }
        rep["png"] = Value::Array(list);
    }
    // 화면과 비교
    if job.compare {
        let pages: Vec<usize> = shown.clone().or_else(|| job.pages.clone()).unwrap_or_else(|| (1..=n).collect());
        if !ready { notes.push("인쇄 모드가 없어 화면 캡처와 쪽별 비교는 뜻이 없어 건너뜀".into()); }
        else if pages.len() != n {
            rep["확인필요"] = json!([{"페이지": 1, "칸": "", "이름": "PDF 전체", "말": format!("페이지 수가 다릅니다 (PDF {}장 · 고른 범위 {}장)", n, pages.len())}]);
            notes.push(format!("PDF 쪽 수({})와 범위의 쪽 수({})가 달라 비교를 건너뜀", n, pages.len()));
        }
        else {
            let (w, h) = px(job.sheet_mm);
            // v2.6.20 이미 연 화면에서 한 페이지씩만 보이게 하며 찍음 (페이지마다 다시 열지 않음) · 칸 자리도 함께
            let mut shots: Vec<Result<(Vec<u8>, Vec<Value>), String>> = vec![];
            for (i, pno) in pages.iter().enumerate() {
                crate::cdp::step(&format!("화면과 같은지 확인 {}/{}", i + 1, n), i + 1, n)?;
                shots.push(match cdp.as_mut() {
                    Ok(c) => { let k = c.eval(&crate::pdfcheck::only_js(i)); c.shot(w, h).map(|b| (b, k.as_str().and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default())) }
                    Err(_) => { let shot = tmp.join(format!("화면_{:02}.png", pno)); screenshot(&browser, &job.html, &format!("page:{}", pno), w, h, &shot, budget).and_then(|_| std::fs::read(&shot).map_err(|e| e.to_string())).map(|b| (b, vec![])) }
                });
            }
            if crate::cdp::stopped() { return Err(crate::cdp::STOPPED.into()); }
            let (list, bad) = crate::pdfcheck::compare(&pdf, &pages, &shots);
            rep["확인필요"] = Value::Array(bad);
            rep["쪽비교"] = Value::Array(list);
        }
    }
    drop(cdp);
    if let Some(pc) = pdfcraft_check(&pdf) { rep["pdfcraft"] = pc; } else { notes.push("pdfcraft-cli가 없어 그 점검은 건너뜀 (있으면 PATH나 PAS_PDFCRAFT 로)".into()); }
    rep["알림"] = json!(notes);
    if crate::cdp::stopped() { return Err(crate::cdp::STOPPED.into()); }
    Ok(rep)
}

pub fn report_text(r: &Value) -> String {
    let mut s = format!("출력: {} ({}쪽 · {} · 범위 {})\n", r["pdf"].as_str().unwrap_or(""), r["쪽수"], r["엔진"].as_str().unwrap_or(""), r["범위"].as_str().unwrap_or(""));
    s += &format!("인쇄 모드: {}\n", if r["인쇄모드"].as_bool() == Some(true) { "준비됨" } else { "없음 (화면 그대로)" });
    if let Some(a) = r["쪽비교"].as_array().filter(|a| !a.is_empty()) {
        s += "출력 점검 (PDF ↔ 화면, 다른 픽셀 비율):\n";
        for x in a { s += &format!("  {}쪽: {} {}\n", x["쪽번호"], x["판정"].as_str().unwrap_or(""), x["다른비율"].as_f64().map(|v| format!("{:.2}%", v * 100.0)).unwrap_or_else(|| x["이유"].as_str().unwrap_or("").to_string())); }
    }
    if let Some(a) = r["확인필요"].as_array().filter(|a| !a.is_empty()) {
        s += "확인이 필요한 곳 (PDF가 화면과 다름):\n";
        for x in a { s += &format!("  {}페이지 · {}: {}\n", x["페이지"], x["이름"].as_str().unwrap_or(""), x["말"].as_str().unwrap_or("")); }
    }
    if let Some(a) = r["png"].as_array().filter(|a| !a.is_empty()) { s += &format!("쪽 그림 {}장: {}\n", a.len(), a[0].as_str().map(|p| Path::new(p).parent().map(|d| d.display().to_string()).unwrap_or_default()).unwrap_or_default()); }
    if !r["pdfcraft"].is_null() { s += &format!("PdfCraft 점검: {}\n", r["pdfcraft"]["결과"]); }
    for n in r["알림"].as_array().cloned().unwrap_or_default() { s += &format!("  · {}\n", n.as_str().unwrap_or("")); }
    s
}

