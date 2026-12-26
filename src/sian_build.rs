//! P-002 시안 만들기(배치조립) 본체 — p002 · pas 두 실행 파일이 같이 쓴다 (v2.6.3에서 p002.rs에서 옮김).
//! 배치표 · 저장 파일 · PAS 문서(.pas.json)를 받아 시안 HTML · 편집기 JSON · 점검 txt를 만든다.
use base64::Engine;
use chrono::{Local, NaiveDate, Datelike};
use image::{DynamicImage, ImageDecoder, ImageReader};
use md5::{Digest, Md5};
#[allow(unused_imports)]
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::{lite, lite::Pic, pdfr, tabread};

pub const VERSION: &str = "P-002 v2.6.30 (Rust+WASM)";
/// 머리줄에 보이는 판 이름
pub const SHOW_VER: &str = "v2.6.30 · 시안 v9.30";
const ADD_DPI: f64 = 300.0; // v2.6.14 작가님이 넣은 그림은 더 곱게 (A3 출력)
const EMBED_DPI: f64 = 150.0; // 시안에 넣는 그림 해상도(블록 실제 크기 기준)
const SRC_DPI: f64 = 300.0; // 원본을 300dpi로 보고 배율을 잰다(가이드 009 §9)
static TEMPLATE: &str = include_str!("../v9/시안틀.html");
static MENU_CSS: &str = concat!(include_str!("../v9/메뉴.css"), include_str!("../v9/웹모드.css"));
/// 시안 손보기 화면(Rust → WASM) — sian/ 크레이트를 wasm-bindgen 으로 묶은 결과
/// 실행 파일을 작게: build.rs 가 눌러 담고, 처음 쓸 때 한 번 풂
static SIAN_WASM_Z: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pas_sian.wasm.z"));
/// v2.6.14 글꼴을 화면 안에 넣음 (Pretendard Variable, OFL) — 어느 PC에서 열어도 · PDF로 내보내도 같은 글자
pub static FONT_WOFF2: &[u8] = include_bytes!("../v9/글꼴/PretendardVariable.woff2");
/// v2.6.14 「HTML 들여오기」 (화면 안에서 HTML 문서를 PAS 칸으로 바꿈)
static HTML_IN: &str = include_str!("../v9/html들여오기.js");
/// 웹 모드 (HTML을 원본 모양 그대로 열기)
static WEB_MODE: &str = concat!(include_str!("../v9/웹모드.js"), "\n", include_str!("../v9/웹모드_고치기.js"), "\n", include_str!("../v9/웹모드_표시.js"), "\n", include_str!("../v9/웹모드_제안.js"));
static SIAN_GLUE: &str = include_str!("../sian/pkg/pas_sian.js");
/// 이 실행 파일에 든 화면의 지문 (같은 판 안에서 고친 것도 구별)
pub fn build_mark() -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in TEMPLATE.as_bytes().iter().chain(SIAN_WASM_Z.iter()).chain(SIAN_GLUE.as_bytes().iter()).chain(HTML_IN.as_bytes().iter()).chain(WEB_MODE.as_bytes().iter()) { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    format!("{:08x}", h as u32)
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#x27;"),
            _ => o.push(c),
        }
    }
    o
}
/// style 안에 넣는 색: 색 글자만 (따옴표 · ; · / 가 들어올 수 없게). 아니면 먹색
fn color(c: &str) -> String {
    let c = pas_core::pal::css(c);
    if c.len() <= 40 && c.bytes().all(|b| b.is_ascii_alphanumeric() || b"#(),.% -".contains(&b)) { c } else { "#333".into() }
}
/// object-position 처럼 낱말 · 숫자 · % 만
fn plain(s: &str) -> bool { s.len() <= 40 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b".% -".contains(&b)) }
/// 배열이 아니면 빈 것으로
fn arr(v: &Value) -> &[Value] { v.as_array().map(|a| a.as_slice()).unwrap_or(&[]) }
/// 자르기 [x0, y0, x1, y1] — 네 숫자가 아니면 전체
fn crop_of(spec: &Value) -> Vec<f64> { spec.get("자르기").and_then(|v| v.as_array()).filter(|a| a.len() == 4).map(|a| a.iter().map(f).collect()).unwrap_or(vec![0.0, 0.0, 1.0, 1.0]) }
fn sv(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        o => o.to_string(),
    }
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}
fn pyfmt(x: f64) -> String {
    // 파이썬 str(float)과 비슷하게: 정수면 .0 없이
    if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{}", x) }
}

// ───────────────────────── 기하 (편집기 v1과 같은 식) ─────────────────────────
struct Geom {
    g: Value,
    cw: f64,
    rh: f64,
}
impl Geom {
    fn new(g: &Value) -> Self {
        let cw = (f(&g["w"]) - f(&g["ml"]) - f(&g["mr"]) - (f(&g["cols"]) - 1.0) * f(&g["gut"])) / f(&g["cols"]);
        let rh = (f(&g["h"]) - f(&g["mt"]) - f(&g["mb"]) - (f(&g["rows"]) - 1.0) * f(&g["rgut"])) / f(&g["rows"]);
        Geom { g: g.clone(), cw, rh }
    }
    fn x(&self, c: f64) -> f64 { f(&self.g["ml"]) + c * (self.cw + f(&self.g["gut"])) }
    fn y(&self, r: f64) -> f64 { f(&self.g["mt"]) + r * (self.rh + f(&self.g["rgut"])) }
    fn w(&self, n: f64) -> f64 { n * self.cw + (n - 1.0) * f(&self.g["gut"]) }
    fn h(&self, m: f64) -> f64 { m * self.rh + (m - 1.0) * f(&self.g["rgut"]) }
}

// ───────────────────────── 그림 자르기 ─────────────────────────
/// 자른 결과를 기억하는 이름: 그림 정보 · 폭 · 높이 · 추가 그림인가 · 원본 그대로 넣기를 먼저 보는가
type CropKey = (String, u64, u64, bool, bool);
struct Cropper {
    src: PathBuf,
    cache: PathBuf,
    #[allow(dead_code)]
    poppler: Option<PathBuf>,
    later: bool, done: std::sync::Mutex<HashMap<CropKey, Result<(Pic, i64, i64), String>>> }
fn md5hex(s: &str) -> String {
    let mut h = Md5::new();
    h.update(s.as_bytes());
    h.finalize().iter().map(|b| format!("{:02x}", b)).collect::<String>()[..16].to_string()
}
fn join_rel(root: &Path, rel: &str) -> PathBuf {
    if Path::new(rel).is_absolute() { return PathBuf::from(rel); } // PAS 문서 제안 미리보기: 그림 폴더를 절대 경로로 줌
    rel.split('/').fold(root.to_path_buf(), |p, s| p.join(s))
}
pub(crate) fn open_oriented(path: &Path) -> Result<DynamicImage, String> {
    let rd = ImageReader::open(path).map_err(|e| e.to_string())?.with_guessed_format().map_err(|e| e.to_string())?;
    let mut dec = rd.into_decoder().map_err(|e| e.to_string())?;
    let ori = dec.orientation().ok();
    let mut im = DynamicImage::from_decoder(dec).map_err(|e| e.to_string())?;
    if let Some(o) = ori {
        im.apply_orientation(o); // 휴대폰 사진: 회전 정보대로 세움
    }
    Ok(im)
}
fn oriented_dims(path: &Path) -> Result<(u32, u32), String> {
    let rd = ImageReader::open(path).map_err(|e| e.to_string())?.with_guessed_format().map_err(|e| e.to_string())?;
    let mut dec = rd.into_decoder().map_err(|e| e.to_string())?;
    let (w, h) = dec.dimensions();
    use image::metadata::Orientation::*;
    Ok(match dec.orientation() {
        Ok(Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH) => (h, w),
        _ => (w, h),
    })
}

/// 문서가 쓰는 그림을 여러 갈래로 나누어 미리 자름 (처음 여는 큰 문서). 결과는 차례로 만들 때 pick 이 씀
fn crop_ahead(cr: &Cropper, plan: &Value, q: &Geom, plan_dir: &Path) {
    let mut jobs: Vec<(&Value, f64, f64, Option<&Path>, bool)> = vec![];
    for b in arr(&plan["쪽"]).iter().flat_map(|p| arr(&p["블록"])) {
        let (w, h) = match pas_core::doc::mm_of(&b["mm"]) { Some(m) => (m[2], m[3]), None => (q.w(f(&b["n"])), q.h(f(&b["m"]))) };
        let root = |sp: &Value| if sp["추가"].as_bool().unwrap_or(false) { Some(plan_dir) } else { None };
        let sp = &b["그림"];
        if sp.is_object() {
            let (gw, gh) = match b.get("보기") { Some(v) => { let s = w.max(h) * f(&v["z"]).clamp(1.0, 20.0); (s, s) } None => (w, h) };
            jobs.push((sp, gw, gh, root(sp), true));
        }
        for pt in arr(&b["자료"]["칸"]) {
            let sp = &pt["그림"];
            if sp.is_object() { jobs.push((sp, w * f(&pt["w"]).max(0.05), h * f(&pt["h"]).max(0.05), root(sp), false)); }
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 8).min(jobs.len());
    std::thread::scope(|sc| for _ in 0..n {
        sc.spawn(|| while let Some(j) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::SeqCst)) {
            // 이상한 그림에서 멈춰도 나머지는 이어 가고, 그 그림은 차례가 왔을 때 까닭을 적음
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { let _ = cr.pick(j.0, j.1, j.2, j.3, j.4); }));
        });
    });
}

/// 자르기 → 화소 자리: ((왼쪽, 위), (폭, 높이))
fn cut_box(c: &[f64], iw: u32, ih: u32) -> ((u32, u32), (u32, u32)) {
    let (w, h) = (iw as f64, ih as f64);
    let (cx0, cy0) = ((c[0] * w).round().max(0.0) as u32, (c[1] * h).round().max(0.0) as u32);
    let (cx1, cy1) = (((c[2] * w).round() as u32).min(iw), ((c[3] * h).round() as u32).min(ih));
    ((cx0, cy0), (cx1.saturating_sub(cx0).max(1), cy1.saturating_sub(cy0).max(1)))
}
/// 칸 크기에 맞춰 줄인 화소 수 (이미 작으면 None)
fn shrink_to(spec: &Value, iw: u32, ih: u32, tw: i64, th: i64) -> Option<(u32, u32)> {
    let (iw, ih) = (iw as f64, ih as f64);
    let (a, b) = (tw as f64 / iw, th as f64 / ih);
    let sc = if spec.get("맞춤").and_then(|v| v.as_str()).unwrap_or("cover") == "cover" { a.max(b) } else { a.min(b) }.min(1.0);
    if sc < 1.0 { Some((((iw * sc).round() as u32).max(1), ((ih * sc).round() as u32).max(1))) } else { None }
}

impl Cropper {
    /// 원본 그대로(raw 를 볼 때) 또는 자른 것. 한 번 구한 것은 기억함
    fn pick(&self, spec: &Value, w_mm: f64, h_mm: f64, root: Option<&Path>, raw: bool) -> Result<(Pic, i64, i64), String> {
        let k = (spec.to_string(), w_mm.to_bits(), h_mm.to_bits(), root.is_some(), raw);
        if let Some(r) = self.done.lock().ok().and_then(|d| d.get(&k).cloned()) { return r; }
        let r = match root.filter(|_| raw).and_then(|d| self.raw(spec, w_mm, h_mm, d)) { Some(r) => Ok(r), None => self.get(spec, w_mm, h_mm, root) };
        if let Ok(mut d) = self.done.lock() { d.insert(k, r.clone()); }
        r
    }
    /// v2.6.14 추가 그림을 다시 줄이지 않고 원본 그대로 넣을 수 있으면 그 바이트 (자르기 · 돌리기 없음, 화소가 칸 크기의 300dpi를 크게 넘지 않음)
    fn raw(&self, spec: &Value, w_mm: f64, h_mm: f64, root: &Path) -> Option<(Pic, i64, i64)> {
        let c = crop_of(spec);
        if c != [0.0, 0.0, 1.0, 1.0] || spec.get("돌리기").and_then(|v| v.as_i64()).unwrap_or(0) != 0 { return None; }
        let path = join_rel(root, &sv(&spec["파일"]));
        let len = fs::metadata(&path).ok()?.len();
        let mut b = [0u8; 12];
        std::io::Read::read_exact(&mut fs::File::open(&path).ok()?, &mut b).ok()?;
        if !(b.starts_with(&[0xff, 0xd8]) || b.starts_with(b"\x89PNG") || &b[8..12] == b"WEBP") { return None; }
        let rd = ImageReader::open(&path).ok()?.with_guessed_format().ok()?;
        let mut dec = rd.into_decoder().ok()?;
        if !matches!(dec.orientation(), Ok(image::metadata::Orientation::NoTransforms)) { return None; }
        let (w, h) = dec.dimensions();
        let (tw, th) = (w_mm / 25.4 * SRC_DPI * 1.15, h_mm / 25.4 * SRC_DPI * 1.15);
        if (w as f64 > tw && h as f64 > th) || (len > 6_000_000) { return None; }
        Some((lite::pic(&path).ok()?, w as i64, h as i64))
    }
    fn page_png(&self, pdf: &Path, page: i64, dpi: i64) -> Result<PathBuf, String> {
        let key = md5hex(&format!("{}|{}|{}", pdf.display(), page, dpi));
        let out = self.cache.join(format!("쪽_{}.png", key));
        if out.exists() {
            return Ok(out);
        }
        // v2.4: poppler 대신 순수 Rust(hayro)로 그림 — 바깥 프로그램 설치가 필요 없음
        let png = pdfr::render_png(pdf, page.max(1) as usize, dpi as f64)?;
        lite::write_file(&out, |w| w.write_all(&png)).map_err(|e| e.to_string())?;
        Ok(out)
    }
    fn pdf_page_mm(&self, pdf: &Path, page: i64) -> Option<(f64, f64)> {
        pdfr::page_mm(pdf, page.max(1) as usize).ok()
    }
    /// spec → (자른 그림 파일, 원본 기준 px 폭, 높이). root: 자료소스 대신 읽을 폴더(추가 그림)
    fn get(&self, spec: &Value, w_mm: f64, h_mm: f64, root: Option<&Path>) -> Result<(Pic, i64, i64), String> {
        let path = join_rel(root.unwrap_or(&self.src), &sv(&spec["파일"]));
        let mut stamp = String::new();
        if root.is_some() {
            // 추가 그림은 같은 이름이 다른 내용일 수 있어 크기 · 시각도 열쇠에 넣음
            let m = fs::metadata(&path).map_err(|e| format!("{}: {}", path.display(), e))?;
            let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
            stamp = format!("|{}|{}", m.len(), t);
        }
        let c = crop_of(spec);
        let (x0, y0, x1, y1) = (c[0], c[1], c[2], c[3]);
        let rot = spec.get("돌리기").and_then(|v| v.as_i64()).unwrap_or(0);
        let dpi_in = if root.is_some() { ADD_DPI } else { EMBED_DPI };
        let tw = ((w_mm / 25.4 * dpi_in).round() as i64).max(1);
        let th = ((h_mm / 25.4 * dpi_in).round() as i64).max(1);
        let key = md5hex(&format!("{}|{}|{}{}", serde_json::to_string(spec).unwrap(), tw, th, stamp));
        let out = self.cache.join(format!("크롭_{}.jpg", key));
        let is_pdf = path.to_string_lossy().to_lowercase().ends_with(".pdf");
        let swap = matches!(rot, 90 | -90 | 270);
        let page = spec.get("쪽").and_then(|v| v.as_i64()).unwrap_or(1);
        let (pw, ph, mm);
        if is_pdf {
            let mut m = self.pdf_page_mm(&path, page).unwrap_or((420.0, 297.0));
            if swap { m = (m.1, m.0); }
            pw = ((x1 - x0) * m.0 / 25.4 * SRC_DPI).round() as i64;
            ph = ((y1 - y0) * m.1 / 25.4 * SRC_DPI).round() as i64;
            mm = m;
        } else {
            let (fw, fh) = oriented_dims(&path).map_err(|e| format!("{}: {}", path.display(), e))?;
            let (fw, fh) = if swap { (fh, fw) } else { (fw, fh) };
            pw = ((x1 - x0) * fw as f64).round() as i64;
            ph = ((y1 - y0) * fh as f64).round() as i64;
            mm = (0.0, 0.0);
        }
        // 만들어 둔 것이 있으면 그것 (쓰다 꺼져 깨진 것이면 다시 만듦)
        if let Some(p) = Some(&out).filter(|p| p.exists()).and_then(|p| lite::pic(p).ok()) { return Ok((p, pw, ph)); }
        if self.later && !is_pdf {
            let (iw, ih) = { let (fw, fh) = oriented_dims(&path)?; let (w, h) = if swap { (fh, fw) } else { (fw, fh) }; let (_, (a, b)) = cut_box(&c, w, h); (a, b) };
            let (nw, nh) = shrink_to(spec, iw, ih, tw, th).unwrap_or((iw, ih));
            let (src, cache, sp, rt) = (self.src.clone(), self.cache.clone(), spec.clone(), root.map(|r| r.to_path_buf()));
            return Ok((lite::later(&out, nw, nh, move || {
                let cr = Cropper { src: src.clone(), cache: cache.clone(), poppler: None, later: false, done: Default::default() };
                cr.get(&sp, w_mm, h_mm, rt.as_deref()).map(|_| ())
            }), pw, ph));
        }
        let mut im = if is_pdf {
            // 렌더 dpi: 잘라 낸 조각이 블록 크기 × 150dpi 이상이 되도록, 넘치지 않게
            let need = (tw as f64 / (x1 - x0).max(1e-3) / (mm.0 / 25.4)).max(th as f64 / (y1 - y0).max(1e-3) / (mm.1 / 25.4));
            let dpi = (need * 1.05).max(60.0).min(300.0) as i64;
            image::open(self.page_png(&path, page, dpi)?).map_err(|e| e.to_string())?
        } else {
            open_oriented(&path).map_err(|e| format!("{}: {}", path.display(), e))?
        };
        im = match rot {
            90 => im.rotate270(), // 반시계 90° (파이썬 Image.rotate(90)과 같음)
            -90 | 270 => im.rotate90(),
            180 | -180 => im.rotate180(),
            _ => im,
        };
        let ((cx0, cy0), (cw, ch)) = cut_box(&c, im.width(), im.height());
        let mut im = im.crop_imm(cx0, cy0, cw, ch);
        if let Some((nw, nh)) = shrink_to(spec, im.width(), im.height(), tw, th) {
            let sc = nw as f64 / im.width() as f64;
            if sc < 0.25 {
                // 아주 크게 줄일 때: 먼저 빠르게 두 배 크기까지 줄이고 마지막만 곱게
                im = im.thumbnail_exact(nw * 2, nh * 2);
            }
            im = im.resize_exact(nw, nh, image::imageops::FilterType::Lanczos3);
        }
        // v2.6.14 투명한 그림(PNG)은 투명한 채로
        if root.is_some() && im.color().has_alpha() && im.to_rgba8().pixels().any(|p| p.0[3] < 250) {
            let mut data = std::io::Cursor::new(vec![]);
            im.write_to(&mut data, image::ImageFormat::Png).map_err(|e| e.to_string())?;
            let data = data.into_inner();
            lite::write_file(&out, |w| w.write_all(&data)).map_err(|e| e.to_string())?;
            return Ok((lite::pic(&out)?, pw, ph));
        }
        let rgb = im.to_rgb8();
        let mut data = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, if root.is_some() { 94 } else { 80 }).encode_image(&rgb).map_err(|e| e.to_string())?;
        lite::write_file(&out, |w| w.write_all(&data)).map_err(|e| e.to_string())?;
        Ok((lite::pic(&out)?, pw, ph))
    }
}

// ───────────────────────── 수행 단계 매트릭스 (선정이유 규칙) ─────────────────────────
fn phase_matrix(manifest: &Value, rules: &Value) -> (Vec<String>, Vec<(String, String, String, HashMap<String, String>)>) {
    let steps = arr(&rules["단계"]);
    let phases: Vec<String> = steps.iter().map(|p| sv(&p["이름"])).collect();
    let linear: Vec<String> = steps.iter().filter(|p| p.get("순서").and_then(|v| v.as_bool()).unwrap_or(true)).map(|p| sv(&p["이름"])).collect();
    let mut rows = vec![];
    for pj in arr(&manifest["프로젝트"]) {
        let text_main = sv(&pj["폴더"]);
        let text_files = arr(&pj["파일"]).iter().map(|x| sv(&x["이름"])).collect::<Vec<_>>().join(" ");
        let mut marks: HashMap<String, String> = HashMap::new();
        for p in steps {
            let words: Vec<String> = arr(&p["말"]).iter().map(sv).collect();
            if words.iter().any(|k| text_main.contains(k.as_str())) {
                marks.insert(sv(&p["이름"]), "●".into());
            } else if words.iter().any(|k| text_files.contains(k.as_str())) {
                marks.insert(sv(&p["이름"]), "○".into());
            }
        }
        if sv(&pj["선정이유"]).contains("까지") {
            // 「A부터 B까지」 → A와 B 사이 단계도 채움
            let hit: Vec<usize> = linear.iter().enumerate().filter(|(_, n)| marks.get(*n).map(|m| m == "●").unwrap_or(false)).map(|(i, _)| i).collect();
            if hit.len() >= 2 {
                for i in *hit.iter().min().unwrap()..=*hit.iter().max().unwrap() {
                    marks.entry(linear[i].clone()).or_insert("◐".into());
                }
            }
        }
        rows.push((sv(&pj["연번"]), sv(&pj["프로젝트명"]), sv(&pj["선정이유"]), marks));
    }
    (phases, rows)
}

fn matrix_html(phases: &[String], rows: &[(String, String, String, HashMap<String, String>)], projs: &Value) -> String {
    let mut h = String::from(r#"<table class="mx"><tr><th>연번</th><th>프로젝트</th><th>선정이유 (폴더 이름)</th>"#);
    for p in phases { h += &format!("<th>{}</th>", esc(p)); }
    h += "</tr>";
    for (no, name, reason, marks) in rows {
        let pr = &projs[format!("P{}", no)];
        let col = if pr.is_null() { "#333".to_string() } else { color(&sv(&pr["색"])) };
        let short = if pr.is_null() { name.clone() } else { sv(&pr["짧은이름"]) };
        h += &format!(r#"<tr><td><span class="dot" style="background:{}">{}</span></td><td class="nm">{}</td><td class="rs">{}</td>"#, col, esc(no), esc(&short), esc(reason));
        for p in phases {
            let mut m = marks.get(p).cloned().unwrap_or_default();
            if m == "◐" { m = r#"<span style="opacity:.35">●</span>"#.into(); } // ◐ 글꼴이 깨지는 PC가 있음
            h += &format!(r#"<td class="m" style="color:{}">{}</td>"#, col, m);
        }
        h += "</tr>";
    }
    h += r#"</table><div class="mxk">● 폴더 이름(선정이유)에 그 단계 말이 있음 · 연한 ● 「A부터 B까지」라서 사이 단계로 채움 · ○ 파일 이름에만 있음 — 규칙으로 읽은 값이라 작가님 확인이 필요합니다</div>"#;
    h
}

fn timeline_html(lg: &Value, col: &str) -> String {
    let items = arr(&lg["목록"]);
    let d = |s: &Value| NaiveDate::parse_from_str(&sv(s), "%Y-%m-%d").ok().filter(|d| (1900..2200).contains(&d.year()));
    let (Some(d0), Some(d1)) = (d(&lg["처음"]), d(&lg["끝"])) else { return String::new() };
    let span = ((d1 - d0).num_days()).max(1) as f64;
    let mut dots = String::new();
    for it in items {
        let Some(at) = d(&it["날짜"]) else { continue };
        let x = (at - d0).num_days() as f64 / span * 100.0;
        dots += &format!(r#"<i style="left:{:.2}%;background:{}" title="{} {}"></i>"#, x, col, esc(&sv(&it["날짜"])), esc(&sv(&it["제목"])));
    }
    let mut months = String::new();
    let mut next = NaiveDate::from_ymd_opt(d0.year(), d0.month(), 1);
    while let Some(m) = next.filter(|m| *m <= d1) {
        let x = ((m - d0).num_days() as f64 / span * 100.0).max(0.0);
        months += &format!(r#"<span style="left:{:.2}%">{:02}.{:02}</span>"#, x, m.year() % 100, m.month());
        next = if m.month() == 12 { NaiveDate::from_ymd_opt(m.year() + 1, 1, 1) } else { NaiveDate::from_ymd_opt(m.year(), m.month() + 1, 1) };
    }
    let half = (items.len() + 1) / 2;
    let mut rows = String::new();
    for (ci, part) in [&items[..half], &items[half..]].iter().enumerate() {
        rows += &format!(r#"<ol start="{}">"#, if ci == 0 { 1 } else { half + 1 });
        for it in part.iter() {
            rows += &format!("<li><b>{}</b> {}</li>", esc(&sv(&it["날짜"]).chars().skip(2).collect::<String>().replace('-', ".")), esc(&sv(&it["제목"])));
        }
        rows += "</ol>";
    }
    format!(r#"<div class="tl"><div class="axis">{}{}</div><div class="tlcols">{}</div><div class="tlk">자료소스 감리일지 파일 {}개의 이름에서 날짜 · 제목을 읽어 자동으로 그림 ({} ~ {})</div></div>"#,
        months, dots, rows, esc(&sv(&lg["건수"])), esc(&sv(&lg["처음"])), esc(&sv(&lg["끝"])))
}

fn toc_html(plan: &Value, projs: &Value) -> String {
    let mut rows = String::new();
    let mut n = 0;
    let mut cur = String::new();
    for pg in arr(&plan["쪽"]) {
        if pg.get("헤더").and_then(|v| v.as_bool()).unwrap_or(true) { n += 1; }
        let sec = sv(&pg["구역"]);
        if sec.starts_with('P') && sec != cur {
            let pr = &projs[&sec];
            rows += &format!(r#"<li><span class="dot" style="background:{}">{}</span>{}<em>{:02}</em></li>"#, color(&sv(&pr["색"])), esc(&sv(&pr["연번"])), esc(&sv(&pr["짧은이름"])), n);
        }
        cur = sec;
    }
    format!(r#"<ol class="toc">{}</ol>"#, rows)
}

fn budget_html(plan: &Value, projs: &Value, manifest: &Value) -> String {
    let mut order: Vec<String> = vec![];
    let mut by: HashMap<String, Vec<String>> = HashMap::new();
    for pg in arr(&plan["쪽"]) {
        let s = sv(&pg["구역"]);
        if !by.contains_key(&s) { order.push(s.clone()); }
        by.entry(s).or_default().push(sv(&pg["이름"]));
    }
    let mut kinds_by: HashMap<String, Value> = HashMap::new();
    for p in arr(&manifest["프로젝트"]) { kinds_by.insert(format!("P{}", sv(&p["연번"])), p["종류별개수"].clone()); }
    let mut rows = String::new();
    for sec in &order {
        let names = &by[sec];
        if sec.starts_with('P') {
            let pr = &projs[sec];
            let mut ks: Vec<(String, String)> = kinds_by.get(sec).and_then(|v| v.as_object()).map(|o| o.iter().map(|(k, v)| (k.clone(), sv(v))).collect()).unwrap_or_default();
            ks.sort();
            let kinds = ks.iter().map(|(k, v)| format!("{} {}", k, v)).collect::<Vec<_>>().join(", ");
            rows += &format!(r#"<tr><td><span class="dot" style="background:{}">{}</span></td><td>{}</td><td>{}</td><td class="n">{}</td><td>{}</td><td class="k">{}</td></tr>"#,
                color(&sv(&pr["색"])), esc(&sv(&pr["연번"])), esc(&sv(&pr["짧은이름"])), esc(&sv(&pr["선정이유"])), names.len(), esc(&names.join(" → ")), esc(&kinds));
        } else {
            rows += &format!(r#"<tr class="cm"><td></td><td>{}</td><td></td><td class="n">{}</td><td>{}</td><td></td></tr>"#, if sec == "C" { "공통" } else { "마무리" }, names.len(), esc(&names.join(" → ")));
        }
    }
    format!(r#"<table class="bd"><tr><th></th><th>프로젝트</th><th>선정이유</th><th>페이지</th><th>페이지 순서</th><th>자료소스에 있는 것 (자료 목록)</th></tr>{}<tr class="tot"><td></td><td>합계</td><td></td><td class="n">{}</td><td colspan="2">PAS 목표 15~30페이지 안</td></tr></table>"#,
        rows, arr(&plan["쪽"]).len())
}

fn kinds_ok(k: &str) -> bool { matches!(k, "img" | "dwg" | "txt" | "tbl" | "role" | "acc") }

// ───────────────────────── 조립 ─────────────────────────
pub struct Out { pub html: PathBuf, pub json: PathBuf, pub txt: PathBuf, pub summary: Vec<(&'static str, usize)> }

pub fn read_json(p: &Path) -> Result<Value, String> {
    let t = fs::read_to_string(p).map_err(|e| format!("{}: {}", p.display(), e))?;
    serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {}", p.display(), e))
}

/// 시안 HTML(혼자 열리는 것) · 편집기 JSON · 점검 글을 모두 써 놓음 (명령줄)
pub fn build(src_root: &Path, work_dir: &Path, out_dir: &Path, plan_arg: &str, tail: &str, poppler: Option<PathBuf>) -> Result<Out, String> {
    let m = compose(src_root, work_dir, out_dir, plan_arg, tail, poppler, false)?;
    m.write()?;
    Ok(m.out)
}
/// 만든 시안: 그림 · 큰 도형 자리는 표만 있음 (lite.rs)
pub struct Made { pub out: Out, html: String, ejson: String, log: String, pics: Vec<Pic>, mark: String, sig: String, nonce: String, told: String }
impl Made {
    /// 본체가 켠 화면에 보내는 HTML — 그림은 /img/ 에서 필요할 때, 큰 도형은 이름만
    pub fn screen(&self) -> Result<String, String> {
        let mut o = Vec::with_capacity(self.html.len() + self.pics.len() * 64);
        // 손보기 프로그램도 글로 싣지 않고 파일로 받음 (브라우저가 받으면서 바로 준비함)
        lite::fill_marks(&self.html, &self.mark, false, &mut o, |n, w| match (n, self.pic(n)) {
            ("바탕지문", _) => w.write_all(self.sig.as_bytes()),
            ("고친기록", _) => w.write_all(self.told.as_bytes()), // 화면에만. 혼자 열리는 시안 HTML에는 안 실음
            ("가벼운화면", _) => write!(w, "<script nonce=\"{}\">window.__pasLite=fetch('/pas.wasm?v={}');</script>", self.nonce, build_mark()),
            (_, Some(p)) => write!(w, r#"src="/img/{}{}" loading="lazy" data-w="{}" data-h="{}""#, p.id, if p.todo.is_some() { lite::SLOW } else { "" }, p.w, p.h),
            _ => Ok(()),
        }).map_err(|e| e.to_string())?;
        String::from_utf8(o).map_err(|e| e.to_string())
    }
    /// 아직 자르지 않은 그림을 뒤에서 만듦 (두 갈래만 — 그동안 손보는 화면이 느려지지 않게)
    pub fn make_pics(&self) {
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|sc| for _ in 0..2 { sc.spawn(|| while let Some(p) = self.pics.get(next.fetch_add(1, std::sync::atomic::Ordering::SeqCst)) { lite::give_way(); let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.make())); }); });
    }
    fn pic(&self, n: &str) -> Option<&Pic> { n.parse::<usize>().ok().and_then(|i| self.pics.get(i)) }
    /// 혼자 열리는 파일들
    pub fn write(&self) -> Result<(), String> {
        let e = |e: std::io::Error| e.to_string();
        lite::write_file(&self.out.html, |w| lite::fill_marks(&self.html, &self.mark, true, w, |n, w| match (n, self.pic(n)) {
            ("프로그램", _) => w.write_all(base64::engine::general_purpose::STANDARD.encode(wasm()).as_bytes()),
            (_, Some(p)) => { w.write_all(b"src=\"")?; lite::data_url(p, w)?; w.write_all(b"\"") }
            _ => Ok(()),
        })).map_err(e)?;
        lite::write_file(&self.out.json, |w| lite::fill_marks(&self.ejson, &self.mark, false, w, |n, w| match self.pic(n) { Some(p) => lite::data_url(p, w), None => Ok(()) })).map_err(e)?;
        fs::write(&self.out.txt, &self.log).map_err(e)
    }
}
pub fn wasm() -> &'static [u8] {
    static W: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    W.get_or_init(|| miniz_oxide::inflate::decompress_to_vec(SIAN_WASM_Z).expect("화면 프로그램 풀기"))
}

/// later = 자르지 않은 그림은 크기만 셈하고, 화면이 부를 때 만듦
pub fn compose(src_root: &Path, work_dir: &Path, out_dir: &Path, plan_arg: &str, tail: &str, poppler: Option<PathBuf>, later: bool) -> Result<Made, String> {
    let plan_path = if Path::new(plan_arg).is_absolute() || (Path::new(plan_arg).components().count() > 1 && Path::new(plan_arg).exists()) { PathBuf::from(plan_arg) } else { work_dir.join(plan_arg) };
    let plan_dir = plan_path.parent().map(|p| p.to_path_buf()).unwrap_or(PathBuf::from("."));
    let plan_name = plan_path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let mut plan = read_json(&plan_path)?;
    let doc_pages = if plan.get("PAS문서").is_some() { &plan["배치표"]["쪽"] } else { &plan["쪽"] };
    if !plan.is_object() || !doc_pages.is_array() { return Err("배치표에 「쪽」이 없습니다".into()); }
    lite::collapse(&mut plan);
    let mut pas_log: Vec<String> = vec![];
    let mut told = String::new();
    // v2.6.3: PAS 문서(.pas.json) — 편집을 배치표에 굳혀서 그대로 그림 (추가 그림은 문서 옆 그림\ 에서)
    if plan.get("PAS문서").is_some() {
        told = script_json(&pas_core::trace::carry(&plan["기록"]).to_string()); // v2.6.29 다시 열어도 고친 과정이 이어지게
        let doc = open_pas(plan, src_root, &plan_dir)?;
        let n = doc.v["그림"].as_object().map(|o| o.len()).unwrap_or(0);
        plan = pas_core::bake::bake_open(&doc); // 그림은 원본 + 보이는 범위(「보기」) 그대로
        pas_log.push(format!("  ▣ PAS 문서 {}판을 읽음 (편집을 배치표에 굳힘 · 추가 그림 {}장은 그림 폴더에서)", sv(&plan["PAS문서판"]), n));
    }
    // 막 만든 폴더에는 자료목록이 아직 없음
    let mf = work_dir.join("자료목록.json");
    let manifest = if mf.exists() { read_json(&mf)? } else { json!({"프로젝트": []}) };
    let mut prep_log: Vec<String> = pas_log;
    // 시안 「저장하기」 파일: 편집상태(손보기 화면이 다시 열 때 쓰는 것)는 빼고,
    // 파일 안에 담아 온 추가 그림은 배치표 옆 추가그림\ 에 없을 때만 풀어 놓음 (있는 파일은 건드리지 않음)
    if let Some(o) = plan.as_object_mut() {
        o.remove("편집상태");
        if let Some(Value::Object(m)) = o.remove("추가그림_데이터") {
            for (rel, v) in m {
                let dst = join_rel(&plan_dir, &rel);
                if dst.exists() { continue; }
                let s = sv(&v);
                let b64 = s.split_once(',').map(|x| x.1).unwrap_or(&s);
                match base64::engine::general_purpose::STANDARD.decode(b64.trim()) {
                    Ok(bytes) => {
                        if let Some(d) = dst.parent() { let _ = fs::create_dir_all(d); }
                        match fs::write(&dst, bytes) { Ok(_) => prep_log.push(format!("  + 저장 파일 안의 추가 그림을 풀어 놓음: {}", rel)), Err(e) => prep_log.push(format!("  ! 추가 그림 풀기 실패 {}: {}", rel, e)) }
                    }
                    Err(_) => prep_log.push(format!("  ! 추가 그림 데이터가 깨짐: {}", rel)),
                }
            }
        }
    }
    prep_plan(&mut plan, &manifest, work_dir, src_root, &plan_dir, &mut prep_log);
    let plan = plan;
    let cache = work_dir.join("크롭");
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let cropper = Cropper { src: src_root.to_path_buf(), cache, poppler, later, done: Default::default() };
    let g = &plan["판"];
    let q = Geom::new(g);
    crop_ahead(&cropper, &plan, &q, &plan_dir);
    let projs = &plan["프로젝트"];
    let mut roles: HashMap<String, Value> = HashMap::new();
    for r in arr(&plan["글자위계"]) { roles.insert(sv(&r["id"]), r.clone()); }
    let rp = |id: &str| roles.get(id).map(|r| f(&r["p"])).filter(|p| *p > 0.0).unwrap_or(match id { "title" => 20.0, "meta" | "num" => 8.0, "cap" => 7.5, _ => 9.0 });
    let (phases, matrix) = phase_matrix(&manifest, &plan["단계규칙"]);
    let mut by_no: HashMap<String, &Value> = HashMap::new();
    let mut files_all: HashSet<String> = HashSet::new();
    for p in arr(&manifest["프로젝트"]) {
        by_no.insert(sv(&p["연번"]), p);
        for x in arr(&p["파일"]) { files_all.insert(sv(&x["경로"])); }
    }

    let mut prep_log = prep_log;
    let preset_json = crate::preset_io::embed_json(work_dir, &mut prep_log);
    let mut report: Vec<String> = prep_log;
    let mut imgs_editor = Map::new();
    let mut pics: Vec<Pic> = vec![];
    let mark: String = { let mut r = [0u8; 16]; crate::inst::random(&mut r); r.iter().map(|b| format!("{:02x}", b)).collect() };
    let mut pages_editor = vec![];
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for k in ["그림", "자료있음", "준비필요", "글슬롯", "역할확인"] { counts.insert(k, 0); }
    let mut sheets = vec![];
    let mut page_no = 0;
    let empty = vec![];
    // 쪽 묶음(둘째 탭줄) — P-004 배치표는 쪽마다 「묶음」이 있음, 없으면 구역으로 나눔
    let mut tab_names: Vec<String> = vec![];
    let mut page_tab: Vec<usize> = vec![];
    {
        let mut pn = 0;
        let mut last_sec = String::new();
        for pg in arr(&plan["쪽"]) {
            let sec = sv(&pg["구역"]);
            let name = if let Some(b) = pg.get("묶음").map(sv).filter(|s| !s.is_empty()) { b } else {
                if sec == "C" { "공통".into() } else if sec == "E" { "마무리".into() } else {
                    if sec != last_sec { pn += 1; }
                    format!("프로젝트{} · {}", pn, sv(&projs[&sec]["짧은이름"]))
                }
            };
            last_sec = sec;
            let i = match tab_names.iter().position(|t| *t == name) { Some(i) => i, None => { tab_names.push(name); tab_names.len() - 1 } };
            page_tab.push(i);
        }
    }
    for (pi, pg) in arr(&plan["쪽"]).iter().enumerate() {
        let sec = sv(&pg["구역"]);
        let pj = if projs[&sec].is_null() { &projs["C"] } else { &projs[&sec] };
        let pc = color(&sv(&pj["색"]));
        let hdr = pg.get("헤더").and_then(|v| v.as_bool()).unwrap_or(true);
        if hdr { page_no += 1; }
        let pno = if hdr { format!("{:02}", page_no) } else { "표지".into() };
        let mut blocks_html: Vec<String> = vec![];
        let mut eblocks: Vec<Value> = vec![];
        report.push(format!("\n[{}] {} · {} — {}", pno, sec, sv(&pg["이름"]), sv(&pg["대제목"])));
        let blocks = pg["블록"].as_array().unwrap_or(&empty);
        for (bi, b) in blocks.iter().enumerate() {
            let k = sv(&b["k"]);
            let css_k: String = k.chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').collect();
            let label = sv(&b["label"]);
            let (c, n, r, m) = (f(&b["c"]), f(&b["n"]), f(&b["r"]), f(&b["m"]));
            // v2.6.9: 밀리미터로 정한 칸은 그 숫자 그대로 (격자 밖)
            let mmv = pas_core::doc::mm_of(&b["mm"]);
            let (x_mm, y_mm, w_mm, h_mm) = match mmv { Some(m) => (m[0], m[1], m[2], m[3]), None => (q.x(c), q.y(r), q.w(n), q.h(m)) };
            let style = format!("left:{:.3}mm;top:{:.3}mm;width:{:.3}mm;height:{:.3}mm", x_mm, y_mm, w_mm, h_mm);
            let bpc = if b["pc"].is_string() && !sv(&b["pc"]).is_empty() { color(&sv(&projs[&sv(&b["pc"])]["색"])) } else { pc.clone() };
            let mut cls: Vec<String> = vec!["blk".into(), format!("k-{}", css_k)];
            if b.get("새칸").and_then(|v| v.as_bool()).unwrap_or(false) { cls.push("newblk".into()); }
            let mut inner = String::new();
            let mut eb = Map::new();
            eb.insert("k".into(), json!(if kinds_ok(&k) { k.clone() } else { "tbl".into() }));
            eb.insert("label".into(), json!(label));
            eb.insert("text".into(), json!(sv(&b["text"])));
            for key in ["c", "n", "r", "m"] { eb.insert(key.into(), b[key].clone()); }
            if let Some(m) = mmv { eb.insert("mm".into(), json!(m)); }
            eb.insert("pc".into(), json!(sv(&b["pc"])));
            let mut has_img = false;
            if let Some(sp) = b.get("그림").filter(|v| v.is_object()) {
                let file = sv(&sp["파일"]);
                let added = sp.get("추가").and_then(|v| v.as_bool()).unwrap_or(false);
                if added && !join_rel(&plan_dir, &file).exists() {
                    report.push(format!("  ! 「{}」 추가 그림이 배치표 옆에 없음: {} — 칸을 비워 둠", label, file));
                    blocks_html.push(format!(r#"<div class="blk k-{} st-need" data-k="{}_{}" style="{};--pc:{}"><div class="lab"><span class="bar"></span>{}</div><div class="state"><b>추가 그림 없음</b> · {}</div></div>"#, css_k, pi, bi, style, bpc, esc(&label), esc(&file)));
                    eblocks.push(Value::Object(eb));
                    *counts.get_mut("준비필요").unwrap() += 1;
                    continue;
                }
                if !added && !files_all.contains(&file) {
                    report.push(format!("  ! 「{}」 그림 파일이 자료목록에 없음: {}", label, file));
                }
                // v2.6.20 보이는 범위를 화면이 자르는 칸: 확대한 만큼 촘촘하게 싣기
                let (gw, gh) = match b.get("보기") { Some(v) => { let s = w_mm.max(h_mm) * f(&v["z"]).clamp(1.0, 20.0); (s, s) } None => (w_mm, h_mm) };
                let got = cropper.pick(sp, gw, gh, if added { Some(&plan_dir) } else { None }, true);
                // v2.6.20 그림 하나를 못 읽어도 문서는 열고, 그 칸에 무엇이 없는지 보임
                let (pic, pw, ph) = match got {
                    Ok(x) => x,
                    Err(e) => {
                        report.push(format!("  ! 「{}」 그림을 읽지 못함: {} — 칸을 비워 둠", label, e));
                        blocks_html.push(format!(r#"<div class="blk k-{} st-need" data-k="{}_{}" style="{};--pc:{}"><div class="lab"><span class="bar"></span>{}</div><div class="state"><b>그림 없음</b> · {}</div></div>"#, k, pi, bi, style, bpc, esc(&label), esc(&file)));
                        eblocks.push(Value::Object(eb));
                        *counts.get_mut("준비필요").unwrap() += 1;
                        continue;
                    }
                };
                let url = format!("⟦{}:{}⟧", mark, pics.len());
                pics.push(pic);
                let fit = sp.get("맞춤").and_then(|v| v.as_str()).filter(|v| ["cover", "contain", "fill", "none", "scale-down"].contains(v)).unwrap_or("cover").to_string();
                let pos = sp.get("위치").and_then(|v| v.as_str()).filter(|v| plain(v)).unwrap_or("50% 50%").to_string();
                inner += &format!(r#"<img class="fill" data-src="{}_{}" {} style="object-fit:{};object-position:{}">"#, pi, bi, url, fit, pos);
                cls.push("hasimg".into());
                has_img = true;
                let (pwm, phm) = (pw as f64 / SRC_DPI * 25.4, ph as f64 / SRC_DPI * 25.4);
                let scale = if fit == "contain" { (w_mm / pwm).min(h_mm / phm) } else { (w_mm / pwm).max(h_mm / phm) };
                let fname = file.rsplit('/').next().unwrap_or("").to_string();
                let src_name = format!("{}{}{}", if added { "추가 · " } else { "" }, fname, sp.get("쪽").map(|p| format!(" p{}", sv(p))).unwrap_or_default());
                let is_pdf = file.to_lowercase().ends_with(".pdf");
                inner += &format!(r#"<div class="src" data-src="{}_{}">{}{}</div>"#, pi, bi, esc(&src_name), if is_pdf { format!(" · 배율 {:.2}", scale) } else { String::new() });
                *counts.get_mut("그림").unwrap() += 1;
                let iid = format!("im{}_{}", pi, bi);
                imgs_editor.insert(iid.clone(), json!(url));
                let mut ei = json!({"id": iid, "pw": pw, "ph": ph, "dpi": SRC_DPI as i64});
                if !is_pdf { ei["photo"] = json!(true); } // 편집기 v1.1: 사진은 글자 pt 점검 안 함
                eb.insert("img".into(), ei);
                eb.insert("fit".into(), json!(fit));
                report.push(format!("  ● 그림  「{}」 ← {}{}", label, src_name, if is_pdf { format!(" (배율 {:.2}, 원본 본문 9pt→{:.1}pt)", scale, 9.0 * scale) } else { " (투시도 · 사진)".into() }));
            } else if let Some(cand) = b.get("후보").and_then(|v| v.as_array()).filter(|a| !a.is_empty()) {
                cls.push("st-have".into());
                let names: Vec<String> = cand.iter().map(|x| sv(x).rsplit('/').next().unwrap_or("").to_string()).collect();
                let note = b.get("메모").map(sv).filter(|s| !s.is_empty()).unwrap_or("자료 있음 — 잘라 넣거나 PDF로 내보내기".into());
                inner += &format!(r#"<div class="state"><b>자료 있음</b> · {}<div class="cand">{}</div></div>"#, esc(&note), names.iter().map(|x| esc(x)).collect::<Vec<_>>().join("<br>"));
                *counts.get_mut("자료있음").unwrap() += 1;
                let missing: Vec<String> = cand.iter().map(sv).filter(|x| !files_all.contains(x)).collect();
                report.push(format!("  ◐ 자료있음 「{}」 ← {} — {}{}", label, names.join(", "), note, if missing.is_empty() { String::new() } else { format!("  ! 목록에 없음: {:?}", missing) }));
                let t = sv(&eb["text"]);
                eb.insert("text".into(), json!(format!("{}자료 있음: {}", if t.is_empty() { String::new() } else { t + "\n" }, names.join(", "))));
            } else if let Some(prep) = b.get("준비").map(sv).filter(|s| !s.is_empty()) {
                cls.push("st-need".into());
                inner += &format!(r#"<div class="state"><b>준비 필요</b> · {}</div>"#, esc(&prep));
                *counts.get_mut("준비필요").unwrap() += 1;
                report.push(format!("  ○ 준비필요 「{}」 — {}", label, prep));
                let t = sv(&eb["text"]);
                eb.insert("text".into(), json!(format!("{}준비 필요: {}", if t.is_empty() { String::new() } else { t + "\n" }, prep)));
            }
            if let Some(gs) = b.get("글슬롯").filter(|v| v.is_object()) {
                cls.push("slot".into());
                let who = gs.get("누가").map(sv).unwrap_or("제미나이".into());
                let n = gs.get("자수").map(sv).unwrap_or("60".into());
                inner += &format!(r#"<div class="slot-tag">✎ 글 슬롯 · {} · {}자 이내</div>"#, esc(&who), esc(&n));
                *counts.get_mut("글슬롯").unwrap() += 1;
                report.push(format!("  ✎ 글슬롯 「{}」 — {} · {}자 · {}", label, who, n, sv(&gs["지시"])));
            }
            if let Some(chk) = b.get("확인").map(sv).filter(|s| !s.is_empty()) {
                cls.push("chk".into());
                *counts.get_mut("역할확인").unwrap() += 1;
                report.push(format!("  ? 확인 「{}」 — {}", label, chk));
            }
            // 복합 칸 안 그림 — 화면(WASM)이 칸 안에 놓음
            if let Some(ps) = b["자료"]["칸"].as_array() {
                for (j, pt) in ps.iter().enumerate() {
                    let Some(sp) = pt.get("그림").filter(|v| v.is_object()) else { continue };
                    let added = sp.get("추가").and_then(|v| v.as_bool()).unwrap_or(false);
                    let file = sv(&sp["파일"]);
                    if added && !join_rel(&plan_dir, &file).exists() { report.push(format!("  ! 「{}」 복합 칸 {}번 추가 그림 없음: {}", label, j + 1, file)); continue; }
                    let (pw_mm, ph_mm) = (w_mm * f(&pt["w"]).max(0.05), h_mm * f(&pt["h"]).max(0.05));
                    match cropper.pick(sp, pw_mm, ph_mm, if added { Some(&plan_dir) } else { None }, false) {
                        Ok((pic, _, _)) => {
                            inner += &format!(r#"<img class="part0" data-src="{}_{}_{}" ⟦{}:{}⟧>"#, pi, bi, j, mark, pics.len());
                            pics.push(pic);
                            report.push(format!("  ● 복합 칸 「{}」 {}번 ← {}", label, j + 1, file.rsplit('/').next().unwrap_or("")));
                        }
                        Err(e) => report.push(format!("  ! 복합 칸 「{}」 {}번 그림 못 넣음: {}", label, j + 1, e)),
                    }
                }
            }
            if b.get("자료").map(|d| d.is_object()).unwrap_or(false) {
                let d = &b["자료"];
                report.push(format!("  ▤ 자료 칸 「{}」 — {}{}", label, sv(&d["종류"]), d["파일"].as_str().map(|f| format!(" · 연결 파일 {}", f)).unwrap_or_default()));
            }
            // 특수 블록 (시안 전용으로 그림, 편집기에는 표 글로 들어감)
            match sv(&b["특수"]).as_str() {
                "단계표" => {
                    inner += &matrix_html(&phases, &matrix, projs);
                    eb.insert("text".into(), json!(matrix.iter().map(|(no, nm, _, mk)| format!("{} {}: {}", no, nm, phases.iter().map(|p| format!("{}{}", p, mk.get(p).cloned().unwrap_or("·".into()))).collect::<Vec<_>>().join(" "))).collect::<Vec<_>>().join("\n")));
                }
                "감리타임라인" => {
                    let lg = by_no.get(&sv(&b["연번"])).map(|p| &p["감리일지"]).unwrap_or(&Value::Null);
                    inner += &timeline_html(lg, &bpc);
                    eb.insert("text".into(), json!(format!("감리일지 {}건 · {} ~ {}", sv(&lg["건수"]), sv(&lg["처음"]), sv(&lg["끝"]))));
                }
                "프로젝트카드" => {
                    let pr = &projs[&sv(&b["pc"])];
                    inner += &format!(r#"<div class="card"><div class="no" style="background:{}">{}</div><div class="nm">{}</div><div class="rs">{}</div><div class="rz">{}</div></div>"#,
                        color(&sv(&pr["색"])), esc(&or(&pr, "번호", "연번")), esc(&sv(&pr["짧은이름"])), esc(&or(&pr, "설명", "선정이유")), esc(&sv(&pr["결과"])));
                }
                "도면목록" => {
                    let dl: Vec<String> = by_no.get(&sv(&b["연번"])).map(|p| arr(&p["파일"])).unwrap_or(&[]).iter().filter(|x| sv(&x["종류"]) == "도면PDF")
                        .map(|x| { let n = sv(&x["이름"]); n.rfind('.').map(|i| n[..i].to_string()).unwrap_or(n) }).collect();
                    inner += &format!(r#"<ol class="dl">{}</ol><div class="tlk" style="margin:0 1.4mm">자료소스 도면 PDF {}장 — 파일 이름을 그대로 읽음</div>"#, dl.iter().map(|x| format!("<li>{}</li>", esc(x))).collect::<String>(), dl.len());
                    eb.insert("text".into(), json!(dl.join("\n")));
                }
                "목차" => inner += &toc_html(&plan, projs),
                _ => {}
            }
            if !label.is_empty() || k == "role" {
                inner = format!(r#"<div class="lab"><span class="bar"></span>{}</div>{}"#, esc(&label), inner);
            }
            let text = sv(&b["text"]);
            if !text.is_empty() && !has_img {
                let tsize = b.get("글자").and_then(|v| v.as_f64()).unwrap_or(if k == "tbl" { rp("cap") } else { rp("body") }); // 「글자」(pt)로 칸마다 바꿀 수 있음
                inner += &format!(r#"<div class="tx" style="font-size:{}pt">{}</div>"#, pyfmt(tsize), esc(&text));
            }
            blocks_html.push(format!(r#"<div class="{}" data-k="{}_{}" style="{};--pc:{}">{}</div>"#, cls.join(" "), pi, bi, style, bpc, inner));
            eblocks.push(Value::Object(eb));
        }
        // 헤더
        let mut head = String::new();
        if hdr {
            let left = [sv(&pj["이름"]), sv(&pj["연도"]), sv(&pj["역할"])].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
            let bc = if sec == "C" || sec == "E" { String::new() } else { format!(r#"<b style="color:{}">PROJECT {}</b> | "#, pc, esc(&sv(&pj["연번"]))) };
            let gap = (f(&g["mt"]) - f(&g["hdrTop"])) * 0.14;
            let ttl_cls = if pg.get("대제목슬롯").and_then(|v| v.as_bool()).unwrap_or(false) { "ttl slot-ttl" } else { "ttl" };
            head = format!(r#"<div class="hdA" style="left:{}mm;right:{}mm;top:{}mm;height:{:.2}mm"><div class="r1" style="font-size:{}pt"><span>{}</span><span class="bc">{}{}</span></div><div class="{}" style="font-size:{}pt">{}</div></div><div class="foot" style="top:{}mm;font-size:{}pt">{:02}</div>"#,
                pyfmt(f(&g["ml"])), pyfmt(f(&g["mr"])), pyfmt(f(&g["hdrTop"])), f(&g["mt"]) - f(&g["hdrTop"]) - gap, pyfmt(rp("meta")), esc(&left), bc, esc(&sv(&pg["이름"])),
                ttl_cls, pyfmt(rp("title")), esc(&sv(&pg["대제목"])), pyfmt(f(&g["footY"])), pyfmt(rp("num")), page_no);
            if let Some(s) = pg.get("대제목출처").map(sv).filter(|s| !s.is_empty()) {
                head += &format!(r#"<div class="ttlsrc" style="right:{}mm;top:{:.1}mm">대제목: {}</div>"#, pyfmt(f(&g["mr"])), f(&g["mt"]) - 3.2, esc(&s));
            }
        }
        let where_ = if sec != "C" && sec != "E" { format!("PROJECT {}", sv(&pj["연번"])) } else if sec == "C" { "공통".into() } else { "마무리".into() };
        sheets.push(format!(r#"<section class="pwrap" data-b="b{}" id="pg{}"><div class="pcap"><b>{}</b> <span style="color:{}">■</span> {} / {}<span class="tpl">틀 {} · 블록 {}개</span></div><div class="sheet" data-p="{}" style="width:{}mm;height:{}mm;--sw:{9}mm;--sh:{10}mm;--pc:{}">{}{}</div></section>"#,
            page_tab[pi], pi, pno, pc, esc(&where_), esc(&sv(&pg["이름"])), esc(&sv(&pg["틀"])), blocks.len(), pi, pyfmt(f(&g["w"])), pyfmt(f(&g["h"])), pc, head, blocks_html.join("")));
        pages_editor.push(json!({"id": format!("pg{}", pi), "sec": sec, "name": sv(&pg["이름"]), "tpl": sv(&pg["틀"]), "title": sv(&pg["대제목"]),
            "hdr": hdr, "blocks": eblocks, "done": false, "note": sv(&pg["메모"]), "under": null}));
    }

    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let summary: Vec<(&'static str, usize)> = vec![
        ("쪽수", arr(&plan["쪽"]).len()), ("그림", counts["그림"]), ("자료있음", counts["자료있음"]),
        ("준비필요", counts["준비필요"]), ("글슬롯", counts["글슬롯"]), ("확인", counts["역할확인"]),
    ];
    let sum_txt = summary.iter().map(|(k, v)| format!("{} {}", k, v)).collect::<Vec<_>>().join(" · ");
    // 1) 시안 HTML — 실행 파일 옆에 시안틀.html이 있으면 그것을, 없으면 안에 넣어 둔 틀을 씀
    let mut tabs = String::from(r#"<button class="tab info" data-tab="info">통합정보</button><span class="tsep"></span><button class="tab" data-tab="all">전체 <small>"#);
    tabs += &format!("{}</small></button>", arr(&plan["쪽"]).len());
    for (i, t) in tab_names.iter().enumerate() {
        let n = page_tab.iter().filter(|x| **x == i).count();
        let short = t.split(" · ").next().unwrap_or(t);
        tabs += &format!(r#"<button class="tab" data-tab="b{}" title="{}">{} <small>{}</small></button>"#, i, esc(t), esc(short), n);
    }
    let why = match plan.get("생성근거").filter(|v| v.is_object()) {
        Some(g) => {
            let own = g["몫"].as_object().map(|o| o.iter().map(|(k, v)| {
                let c = if k.starts_with("프로그램") { "p" } else if k.starts_with("AI") { "a" } else { "u" };
                format!(r#"<span class="{}">{} {}</span>"#, c, esc(k), esc(&sv(v)))
            }).collect::<String>()).unwrap_or_default();
            format!(r#"<div class="sumline">이 배치표는 <b>배치생성 프로그램</b>이 규칙 <code>{}</code> · 설정 <code>{}</code> · 쪽분류 <code>{}</code>로 만들었습니다(AI가 짜 넣지 않음). 판 점검: {}</div><div class="own">{}</div><div class="mut" style="margin-top:6px">쪽마다 왜 그 쪽 종류가 골라졌는지(조건 · 점수 · 가점 · 채움률)와 사람이 만든 배치표와의 비교는 07 결과 폴더의 <code>생성점검_….txt</code>에 있습니다. 칸 이름 위 「?」는 작가님 확인, 점선은 AI/작가 글 칸.</div>"#,
                esc(&sv(&g["규칙"])), esc(&sv(&g["설정"])), esc(&g["쪽분류"].as_array().map(|a| a.iter().map(sv).collect::<Vec<_>>().join(", ")).unwrap_or_default()),
                esc(&if g["판 점검"].is_string() { sv(&g["판 점검"]) } else { g["판 점검"].to_string() }), own)
        }
        None => r#"<div class="sumline">이 시안의 배치표는 규칙으로 자동 생성한 것이 아니라 손으로(또는 시안에서 손봐서) 만든 것입니다.</div>"#.to_string(),
    };
    let tpl = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("시안틀.html"))).filter(|p| p.exists())
        .and_then(|p| fs::read_to_string(p).ok()).unwrap_or(TEMPLATE.to_string());
    let tpl = tpl.replacen("/*DARK*/", &format!("{}/*DARK*/", MENU_CSS), 1); // v2.6.21 메뉴바 · 아이콘줄 모양 (어두운 화면 셈에 들어가게 앞에)
    let now = Local::now();
    // v2.6.16 어두운 화면 덮어쓰기는 틀의 CSS에서 만듦
    let dark = match (tpl.find("<style>"), tpl.find("</style>")) { (Some(a), Some(b)) if a < b => pas_core::dark::css(&tpl[a + 7..b]), _ => String::new() };
    // 틀의 스크립트에만 이번에 만든 표를 붙임 (본체는 이 표가 있는 스크립트만 돌게 함) — 문서 글을 넣기 전에
    let mut rnd = [0u8; 16];
    crate::inst::random(&mut rnd);
    let nonce: String = rnd.iter().map(|b| format!("{:02x}", b)).collect();
    let tpl = tpl.replace("<script", &format!("<script nonce=\"{}\"", nonce)).replacen("<head>", &format!("<head>\n<meta name=\"pas-nonce\" content=\"{}\">", nonce), 1).replace("/*DARK*/", &dark);
    let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
    let light = serde_json::to_string(&plan).map_err(|e| e.to_string())?;
    // 틀 채우기는 한 번에: 문서 속 「{{배치표}}」 같은 글이 다시 바뀌지 않게
    let html_out = fill(&tpl, &[
        ("WASM_GLUE", SIAN_GLUE.to_string()),
        ("WASM_B64", format!("⟦{}:프로그램⟧", mark)),
        ("바탕지문", format!("⟦{}:바탕지문⟧", mark)),
        ("고친기록", format!("⟦{}:고친기록⟧", mark)),
        ("가벼운화면", format!("⟦{}:가벼운화면⟧", mark)),
        ("글꼴", b64(FONT_WOFF2)),
        ("HTML들여오기", HTML_IN.to_string()),
        ("웹모드", WEB_MODE.to_string()),
        ("판가로", pyfmt(f(&g["w"]))), ("판세로", pyfmt(f(&g["h"]))),
        ("만든때", now.format("%Y-%m-%d %H:%M").to_string()),
        ("버전", SHOW_VER.to_string()),
        ("요약", sum_txt.clone()),
        ("쪽배분", budget_html(&plan, projs, &manifest)),
        ("탭", tabs),
        ("생성근거", why),
        ("쪽들", sheets.join("\n")),
        ("배치표", script_json(&light)),
        ("라이브러리", script_json(&newest_lib(work_dir, &plan_dir))),
        ("칸프리셋", script_json(&preset_json)),
        ("배치표이름", esc(&plan_name).replace('\\', "").replace(['\n', '\r'], " ")),
    ]);
    let hp = out_dir.join(format!("010_PAS-Project_배치시안{}.html", tail));
    // 2) 편집기 v1.1 JSON
    let mut eprojs = Map::new();
    let cname = sv(&projs["C"]["이름"]);
    let ccol = sv(&projs["C"]["색"]);
    eprojs.insert("C".into(), json!({"name": cname, "year": "", "role": "", "color": ccol}));
    eprojs.insert("E".into(), json!({"name": cname, "year": "", "role": "", "color": ccol}));
    for (key, pr) in projs.as_object().unwrap() {
        if key.starts_with('P') {
            eprojs.insert(key.clone(), json!({"name": sv(&pr["이름"]), "year": sv(&pr["연도"]), "role": sv(&pr["역할"]), "color": sv(&pr["색"])}));
        }
    }
    let roles_e: Vec<Value> = arr(&plan["글자위계"]).iter().map(|r| json!({"id": r["id"], "name": r["name"], "o": r["o"], "p": r["p"], "b": r["b"]})).collect();
    let cur = pages_editor.first().map(|p| p["id"].clone()).unwrap_or(json!(""));
    let edoc = json!({"plan": g, "hdr": "A", "roles": roles_e, "projs": eprojs, "pages": pages_editor, "tpls": {}, "cur": cur});
    let jp = out_dir.join(format!("010_PAS-Project_편집기v1.1_불러오기{}.json", tail));
    let ejson = serde_json::to_string(&json!({"version": "PAS 포트폴리오 레이아웃 편집기 v1.1 (P-002 배치조립으로 만듦)",
        "saved": now.format("%Y-%m-%dT%H:%M:%S").to_string(), "doc": edoc, "imgs": imgs_editor})).map_err(|e| e.to_string())?;
    // 3) 점검
    let tp = out_dir.join(format!("010_PAS-Project_배치점검{}.txt", tail));
    let mut lines = vec![
        format!("[{}] {} · {} ({})", VERSION, now.format("%Y-%m-%d %H:%M"), plan_name, sv(&plan["버전"])),
        "기호: ● 그림 넣음 · ◐ 자료 있음(아직 안 넣음) · ○ 준비 필요(자료 없음) · ✎ 글 슬롯(AI) · ? 작가님 확인".into(),
        format!("요약: {}", sum_txt),
    ];
    if let Some(log) = plan.get("손본내역").and_then(|v| v.as_array()) {
        lines.push(format!("\n[시안에서 손본 내역 {}건]", log.len()));
        for l in log { lines.push(format!("  · {}", sv(l))); }
    }
    lines.extend(report);
    let sig = lite::screen_sig(&light).unwrap_or_default();
    Ok(Made { out: Out { html: hp, json: jp, txt: tp, summary }, html: html_out, ejson, log: lines.join("\n") + "\n", pics, mark, sig, nonce, told })
}

/// <script> 안에 넣는 JSON: 「<」를 모두 \u003c 로 (글자 값은 그대로, 태그로 읽히지 않음)
fn script_json(j: &str) -> String { j.replace('<', "\\u003c") }
/// 틀의 {{이름}} 자리를 한 번에 채움 (넣은 글 안의 {{…}} 는 건드리지 않음)
fn fill(tpl: &str, vals: &[(&str, String)]) -> String {
    let mut o = String::with_capacity(tpl.len() + vals.iter().map(|v| v.1.len()).sum::<usize>());
    let mut rest = tpl;
    while let Some(i) = rest.find("{{") {
        o.push_str(&rest[..i]);
        let tail = &rest[i + 2..];
        match vals.iter().find(|(k, _)| tail.strip_prefix(k).map(|t| t.starts_with("}}")).unwrap_or(false)) {
            Some((k, v)) => { o.push_str(v); rest = &tail[k.len() + 2..]; }
            None => { o.push('{'); rest = &rest[i + 1..]; }
        }
    }
    o.push_str(rest);
    o
}

/// 가장 최근에 저장된 배치표 찾기 (작업소스의 배치표*.json · 내보내기 폴더의 배치표*.json)
/// 배치표를 읽은 뒤: ① 감리일지 → 타임라인 자료 칸 ② 엑셀 · CSV로 연결된 자료 칸을 다시 읽음 (06\표자료\ · 06\ · 배치표 옆 · 자료소스)
fn prep_plan(plan: &mut Value, manifest: &Value, work: &Path, src: &Path, plan_dir: &Path, log: &mut Vec<String>) {
    let mut gamri: HashMap<String, Value> = HashMap::new();
    for p in manifest["프로젝트"].as_array().cloned().unwrap_or_default() { gamri.insert(sv(&p["연번"]), p["감리일지"].clone()); }
    let Some(pages) = plan["쪽"].as_array_mut() else { return };
    for pg in pages.iter_mut() {
        let Some(bs) = pg["블록"].as_array_mut() else { continue };
        for b in bs.iter_mut() {
            if sv(&b["특수"]) == "감리타임라인" && !b["자료"].is_object() {
                let lg = gamri.get(&sv(&b["연번"])).cloned().unwrap_or(Value::Null);
                let mut items: Vec<Value> = lg["목록"].as_array().cloned().unwrap_or_default().iter().map(|it| json!({"날짜": sv(&it["날짜"]), "제목": sv(&it["제목"]), "중요": false})).collect();
                tabread::auto_key(&mut items);
                b["자료"] = json!({"종류": "타임라인", "항목": items, "옵션": {"목록": "모두", "열": 2, "작은점": true}, "출처": "자료소스 감리일지 파일 이름"});
            }
            let Some(fname) = b["자료"]["파일"].as_str().map(|s| s.to_string()) else { continue };
            // 화면에서 칸을 직접 고친 표는 「엑셀 다시 읽기」를 누를 때만 파일 값으로 덮음 (v2.6.3)
            if b["자료"]["손봄"].as_bool().unwrap_or(false) { log.push(format!("  · 화면에서 고친 표라 엑셀을 다시 읽지 않음: {}", fname)); continue; }
            let cands = [work.join("표자료").join(&fname), work.join(&fname), plan_dir.join(&fname), plan_dir.join("표자료").join(&fname), src.join(&fname)];
            let Some(path) = cands.iter().find(|p| p.exists()) else { log.push(format!("  ! 연결 파일 없음: {} — 시안에 저장된 표를 그대로 씀 (06\\표자료\\에 두면 다시 읽음)", fname)); continue };
            let low = fname.to_lowercase();
            let sheets = if low.ends_with(".csv") || low.ends_with(".tsv") || low.ends_with(".txt") {
                fs::read(path).map(|b| vec![(String::new(), tabread::parse_tsv(&String::from_utf8_lossy(&b)))]).map_err(|e| e.to_string())
            } else { fs::read(path).map_err(|e| e.to_string()).and_then(tabread::xlsx_sheets) };
            match sheets {
                Ok(sh) => {
                    let want = b["자료"]["시트"].as_str().map(|s| s.to_string());
                    let pick = sh.iter().find(|s| Some(&s.0) == want.as_ref()).or_else(|| sh.iter().find(|s| !s.1.is_empty())).cloned();
                    if let Some((name, rows)) = pick {
                        let keep: Vec<(String, String, Value)> = b["자료"]["항목"].as_array().cloned().unwrap_or_default().iter().map(|x| (sv(&x["날짜"]), sv(&x["제목"]), x.clone())).collect();
                        let n = rows.len();
                        tabread::rows_into(&mut b["자료"], rows);
                        // 타임라인: 작가님이 켜고 끈 중요 · 숨김은 같은 날짜 · 제목이면 그대로
                        if let Some(items) = b["자료"]["항목"].as_array_mut() { for it in items.iter_mut() { if let Some(o) = keep.iter().find(|k| k.0 == sv(&it["날짜"]) && k.1 == sv(&it["제목"])) { for f in ["중요", "숨김"] { if !o.2[f].is_null() { it[f] = o.2[f].clone(); } } } } }
                        if !name.is_empty() { b["자료"]["시트"] = json!(name); }
                        log.push(format!("  ▤ 연결 파일 다시 읽음: {} ({}줄)", path.display(), n));
                    }
                }
                Err(e) => log.push(format!("  ! 연결 파일을 읽지 못함: {} — {}", path.display(), e)),
            }
        }
    }
}
/// 내 견본 라이브러리: 06 · 10 · 배치표 옆의 레이아웃_라이브러리*.json 가운데 가장 최근 것
fn newest_lib(work: &Path, plan_dir: &Path) -> String {
    let exp = work.parent().map(|p| p.join("10_배치표 내보내기")).unwrap_or_default();
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for d in [work, exp.as_path(), plan_dir] {
        let Ok(rd) = fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !(name.starts_with("레이아웃_라이브러리") && name.to_lowercase().ends_with(".json")) { continue; }
            let Ok(m) = e.metadata().and_then(|m| m.modified()) else { continue };
            if best.as_ref().map(|(t, _)| m > *t).unwrap_or(true) { best = Some((m, e.path())); }
        }
    }
    best.and_then(|(_, p)| fs::read_to_string(p).ok()).filter(|t| serde_json::from_str::<Value>(t).is_ok()).unwrap_or("{}".into())
}
pub fn newest_plan(work: &Path, exp: &Path) -> Option<PathBuf> { plans(work, exp).into_iter().next() }
/// 배치표 · PAS 문서들, 최근 것부터
pub fn plans(work: &Path, exp: &Path) -> Vec<PathBuf> {
    // (파일 시각, 이름 끝의 저장 시각, 길)
    let mut all: Vec<(std::time::SystemTime, String, PathBuf)> = vec![];
    for d in [work, exp] {
        let Ok(rd) = fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !((name.starts_with("배치표") && name.to_lowercase().ends_with(".json")) || (pas_core::docname::is_doc(&name) && !pas_core::docname::is_backup(&name))) { continue; } // v2.6.3: PAS 문서도 (판 백업은 빼고)
            let Ok(m) = e.metadata().and_then(|m| m.modified()) else { continue };
            all.push((m, name_time(&name), e.path()));
        }
    }
    // v2.6.20 폴더를 복사하면 파일 시각이 뒤섞임 → 이름의 저장 시각이 가장 늦은 문서와 견주어 문서 안 「고친때」가 늦은 쪽
    all.sort_by(|a, b| b.0.cmp(&a.0));
    let Some(by_file) = all.first() else { return vec![] };
    let mut first: Option<PathBuf> = None;
    // (아직 오지 않은 시각은 시계가 틀린 PC에서 저장한 것이라 믿지 않음)
    let now = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let by_name = all.iter().filter(|x| !x.1.is_empty() && x.1 <= now).max_by(|a, b| (&a.1, a.0).cmp(&(&b.1, b.0)));
    if let Some(n) = by_name.filter(|n| n.2 != by_file.2) {
        let (a, b) = (saved_at(&n.2), saved_at(&by_file.2));
        if !a.is_empty() && !b.is_empty() && a > b { first = Some(n.2.clone()); }
    }
    let rest = all.iter().map(|x| x.2.clone()).filter(|p| Some(p) != first.as_ref()).collect::<Vec<_>>();
    first.into_iter().chain(rest).collect()
}
/// 이름에 적힌 저장 시각이 지금보다 하루 넘게 뒤이면 그 시각을 읽기 좋게 (하루까지는 다른 나라에서 저장한 것)
pub fn ahead(p: &Path) -> Option<String> {
    let t = name_time(&p.file_name()?.to_string_lossy());
    let lim = (Local::now() + chrono::Duration::days(1)).format("%Y%m%d-%H%M%S").to_string();
    if t.is_empty() || t <= lim { return None; }
    Some(format!("{}년 {}월 {}일 {}:{}", t.get(..4)?, t.get(4..6)?.trim_start_matches('0'), t.get(6..8)?.trim_start_matches('0'), t.get(9..11)?, t.get(11..13)?))
}
/// 이름 끝의 `_YYYYMMDD-HHMMSS` (없으면 빈 글)
fn name_time(name: &str) -> String {
    let n = pas_core::docname::stem(name);
    let t = n.rsplit('_').next().unwrap_or("");
    if t.len() == 15 && t.char_indices().all(|(i, c)| if i == 8 { c == '-' } else { c.is_ascii_digit() }) { t.to_string() } else { String::new() }
}
/// 문서 안 「고친때」 (YYYYMMDD-HHMMSS)
fn saved_at(p: &Path) -> String {
    let Ok(b) = fs::read_to_string(p) else { return String::new() };
    let Ok(v) = serde_json::from_str::<Value>(b.trim_start_matches('\u{feff}')) else { return String::new() };
    let t = sv(&v["고친때"]);
    if name_time(&format!("_{}", t)).is_empty() { String::new() } else { t }
}

#[cfg(test)]
mod newest_test {
    use super::*;
    fn put(d: &Path, n: &str, t: &str, age: u64) {
        fs::write(d.join(n), if t.is_empty() { "{}".to_string() } else { format!("{{\"고친때\":\"{}\"}}", t) }).unwrap();
        fs::File::options().write(true).open(d.join(n)).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(age)).unwrap();
    }
    #[test]
    fn newest_by_document_time() {
        let d = std::env::temp_dir().join(format!("pas_newest_{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let none = d.join("없음");
        let name = || newest_plan(&none, &d).unwrap().file_name().unwrap().to_string_lossy().to_string();
        put(&d, "가_20251225-035545.pas.json", "20251225-035545", 100);
        put(&d, "가_20251225-005430.pas.json", "20251225-005430", 1); // 복사하며 나중에 쓰인 옛 문서
        assert_eq!(name(), "가_20251225-035545.pas.json");
        put(&d, "가_20251225-005430.pas.json", "20251226-100000", 1); // 이름은 옛것이지만 나중에 고친 문서 (명령줄)
        assert_eq!(name(), "가_20251225-005430.pas.json");
        put(&d, "배치표_v4.json", "", 0); // 저장 시각이 없는 배치표는 예전처럼 파일 시각
        assert_eq!(name(), "배치표_v4.json");
        fs::remove_file(d.join("배치표_v4.json")).unwrap();
        put(&d, "가_29991231-000000.pas.json", "29991231-000000", 50); // 시계가 틀린 PC의 문서가 늘 이기지 않게
        assert_eq!(name(), "가_20251225-005430.pas.json");
        let _ = fs::remove_dir_all(&d);
    }
}

/// 앞 값이 비면 뒤 값 (통합정보에서 고친 번호 · 설명이 먼저)
fn or(v: &Value, a: &str, b: &str) -> String { let x = sv(&v[a]); if x.trim().is_empty() { sv(&v[b]) } else { x } }

/// 그림 지정 → 그 그림(돌리기 · 자르기까지)의 가로/세로 비. gmap = 문서의 「그림」 지도
pub fn ratio(gmap: &Value, src_root: &Path, plan_dir: &Path, sp: &Value) -> Option<f64> {
    let mut file = sv(&sp["파일"]);
    let added = sp.get("추가").and_then(|x| x.as_bool()).unwrap_or(false);
    if added { if let Some(t) = gmap.get(&file).and_then(|t| t.as_str()) { file = t.to_string(); } }
    let path = join_rel(if added { plan_dir } else { src_root }, &file);
    let rot = sp.get("돌리기").and_then(|v| v.as_i64()).unwrap_or(0);
    let swap = matches!(rot, 90 | -90 | 270);
    let (w, h) = if file.to_lowercase().ends_with(".pdf") {
        pdfr::page_mm(&path, sp.get("쪽").and_then(|v| v.as_i64()).unwrap_or(1).max(1) as usize).ok()?
    } else { let (a, b) = oriented_dims(&path).ok()?; (a as f64, b as f64) };
    let (w, h) = if swap { (h, w) } else { (w, h) };
    let c: Vec<f64> = sp.get("자르기").and_then(|x| x.as_array()).map(|a| a.iter().map(f).collect()).filter(|c: &Vec<f64>| c.len() == 4).unwrap_or(vec![0.0, 0.0, 1.0, 1.0]);
    let (cw, ch) = ((c[2] - c[0]) * w, (c[3] - c[1]) * h);
    if cw > 0.0 && ch > 0.0 { Some(cw / ch) } else { None }
}
/// PAS 문서를 읽음. 예전 저장본의 줄인 그림은 원본 파일의 비율로 되찾음 (v2.6.30)
pub fn open_pas(v: Value, src_root: &Path, plan_dir: &Path) -> Result<pas_core::PasDoc, String> {
    let gmap = v["그림"].clone();
    Ok(pas_core::doc::load_value_with(v, &Local::now().format("%Y%m%d-%H%M%S").to_string(), &|sp| ratio(&gmap, src_root, plan_dir, sp))?.doc)
}
/// PAS 문서 → 배치표 (pas_core::bake). 그림 비율은 원본 파일에서 잼(보이는 범위를 자르기로 바꿀 때 씀)
pub fn bake_pas(v: Value, src_root: &Path, plan_dir: &Path) -> Result<(Value, usize), String> {
    let doc = open_pas(v, src_root, plan_dir)?;
    let gmap = &doc.v["그림"];
    let (plan, _log) = pas_core::bake::bake(&doc, &|sp| ratio(gmap, src_root, plan_dir, sp));
    Ok((plan, gmap.as_object().map(|o| o.len()).unwrap_or(0)))
}

#[cfg(test)]
mod safe_tests {
    use super::*;
    #[test]
    fn values_stay_values() {
        assert_eq!(color("#2E6E79"), "#2E6E79");
        assert_eq!(color("$3"), "var(--c3)");
        assert_eq!(color("rgb(1, 2, 3)"), "rgb(1, 2, 3)");
        for bad in ["\" onmouseover=\"x", "red;background:url(//a)", "<img>"] { assert_eq!(color(bad), "#333"); }
        assert!(plain("44% 50%") && plain("center top") && !plain("50%\"><img"));
        let out = fill("a {{x}} {b} {{y}} {{z}}", &[("x", "{{y}}".into()), ("y", "Y".into())]);
        assert_eq!(out, "a {{y}} {b} Y {{z}}");
        assert!(!script_json(r#"{"a":"</script><!--"}"#).contains('<'));
    }
}
