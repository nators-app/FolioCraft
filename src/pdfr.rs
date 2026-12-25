//! PDF 읽기 — 순수 Rust(hayro). poppler 같은 바깥 프로그램 없이 쪽 수 · 쪽 크기 · 쪽 그림을 만든다.
//! (P-002 · P-004가 같이 쓴다. 바깥 설치가 필요 없어서 작가님 PC에서 exe만 있으면 돈다.)
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{render, PixmapSettings, RenderCache, RenderSettings};
use std::path::Path;

thread_local! {
    // 마지막에 연 PDF 하나를 들고 있음 — 같은 PDF의 여러 쪽을 그릴 때 파일을 다시 읽지 않게
    static LAST: std::cell::RefCell<Option<(std::path::PathBuf, std::rc::Rc<Pdf>)>> = const { std::cell::RefCell::new(None) };
}
fn open(path: &Path) -> Result<std::rc::Rc<Pdf>, String> {
    if let Some(p) = LAST.with(|l| l.borrow().as_ref().filter(|(k, _)| k == path).map(|(_, p)| p.clone())) {
        return Ok(p);
    }
    let data = std::fs::read(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let pdf = std::rc::Rc::new(Pdf::new(data).map_err(|e| format!("{}: PDF를 열지 못함 ({:?})", path.display(), e))?);
    LAST.with(|l| *l.borrow_mut() = Some((path.to_path_buf(), pdf.clone())));
    Ok(pdf)
}

/// 쪽 수
#[allow(dead_code)]
pub fn page_count(path: &Path) -> Result<usize, String> {
    Ok(open(path)?.pages().len())
}

/// 쪽 크기(mm, 회전 반영) — 쪽 번호는 1부터
pub fn page_mm(path: &Path, page: usize) -> Result<(f64, f64), String> {
    let pdf = open(path)?;
    let pages = pdf.pages();
    let pg = pages.get(page.max(1) - 1).ok_or(format!("{}: {}쪽이 없음 (전체 {}쪽)", path.display(), page, pages.len()))?;
    let (w, h) = pg.render_dimensions();
    Ok((w as f64 / 72.0 * 25.4, h as f64 / 72.0 * 25.4))
}

/// 쪽을 그림(RGBA PNG 바이트)으로 — dpi는 그림 한 변이 16000px를 넘지 않게 줄인다
pub fn render_png(path: &Path, page: usize, dpi: f64) -> Result<Vec<u8>, String> {
    let pdf = open(path)?;
    let n = pdf.pages().len();
    if page > n { return Err(format!("{}: {}쪽이 없음 (전체 {}쪽)", path.display(), page, n)); }
    draw(&pdf, page.max(1) - 1, dpi).map_err(|e| format!("{}: {}쪽 {}", path.display(), page, e))
}
/// 방금 만든 PDF의 쪽마다 크기(mm)
#[allow(dead_code)] // 화면 프로그램만 씀
pub fn sizes(data: Vec<u8>) -> Result<Vec<(f64, f64)>, String> {
    let pdf = Pdf::new(data).map_err(|e| format!("만든 PDF를 열지 못함 ({:?})", e))?;
    Ok(pdf.pages().iter().map(|p| { let (w, h) = p.render_dimensions(); (w as f64 / 72.0 * 25.4, h as f64 / 72.0 * 25.4) }).collect())
}
/// 방금 만든 PDF의 모든 쪽을 차례로 그림으로: f(번호 0부터, 전체, PNG)
#[allow(dead_code)]
pub fn each_png(data: Vec<u8>, dpi: f64, mut f: impl FnMut(usize, usize, Vec<u8>) -> Result<(), String>) -> Result<(), String> {
    let pdf = Pdf::new(data).map_err(|e| format!("만든 PDF를 열지 못함 ({:?})", e))?;
    let n = pdf.pages().len();
    for i in 0..n { let g = draw(&pdf, i, dpi)?; f(i, n, g)?; }
    Ok(())
}
fn draw(pdf: &Pdf, i: usize, dpi: f64) -> Result<Vec<u8>, String> {
    let pages = pdf.pages();
    let pg = pages.get(i).ok_or("쪽이 없음")?;
    let (w, h) = pg.render_dimensions();
    let mut s = (dpi / 72.0) as f32;
    let big = w.max(h) * s;
    if big > 16000.0 { s *= 16000.0 / big; }
    let cache = RenderCache::new();
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        render(pg, &cache, &InterpreterSettings::default(), &RenderSettings::default(), &PixmapSettings { x_scale: s, y_scale: s, bg_color: WHITE })
    }));
    let pm = res.map_err(|_| "그리다 멈춤(PDF 해석 오류)".to_string())?;
    pm.into_png().map_err(|e| format!("PNG 만들기 실패: {:?}", e))
}
