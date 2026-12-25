//! v2.6.20 화면의 「인쇄용 PDF」 — 화면이 넘긴 문서(HTML 한 덩어리)를 화면 없는 브라우저로 PDF 파일로 만들어 내보내기 폴더에 둠. 한 번에 하나만.
use crate::cdp::{with_ctl, Ctl, STOPPED};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

static NOW: Mutex<Option<Arc<Ctl>>> = Mutex::new(None);
pub struct Turn;
impl Drop for Turn { fn drop(&mut self) { if let Ok(mut g) = NOW.lock() { *g = None; } } }
pub struct Tmp(pub PathBuf);
impl Drop for Tmp { fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); } }

pub fn now() -> String { NOW.lock().ok().and_then(|g| g.as_ref().map(|c| c.now())).unwrap_or_default() }
pub fn stop() { if let Ok(g) = NOW.lock() { if let Some(c) = g.as_ref() { c.cancel(); } } }

pub fn clean(n: &str) -> String { crate::fsname::clean(&n.chars().take(80).collect::<String>(), "포트폴리오") }

/// 저장할 폴더에 쓸 수 없으면 그 까닭 (디스크 가득 · 읽기 전용 · 끊긴 드라이브). 1MB를 써 보고 바로 지움
pub fn blocked(exp: &Path) -> Option<String> {
    let p = exp.join(format!(".확인.{}-0.쓰는중", std::process::id()));
    let r = std::fs::write(&p, vec![0u8; 1 << 20]);
    let _ = std::fs::remove_file(&p);
    r.err().map(|e| format!("파일을 저장하지 못했습니다. {}", crate::fsname::why(&e, exp)))
}
/// 한 번에 하나만: 차례를 잡음 (놓으면 끝)
pub fn turn() -> Result<(Arc<Ctl>, Turn), (u16, String)> {
    let c = Arc::new(Ctl::default());
    let mut g = NOW.lock().map_err(|_| (500u16, "파일 만들기를 시작하지 못했습니다".to_string()))?;
    if g.is_some() { return Err((409, "다른 파일을 만드는 중입니다. 끝난 뒤 다시 눌러 주세요".into())); }
    *g = Some(c.clone());
    Ok((c, Turn))
}
/// exp = 내보내기 폴더, dir = 화면에 보이는 그 이름
pub fn make(exp: &Path, dir: &str, name: &str, mm: (f64, f64), html: &[u8]) -> Result<Value, (u16, String)> {
    let e5 = |e: String| (500u16, e);
    if html.len() < 100 { return Err((400, "내보낼 페이지가 없습니다".into())); }
    let (c, _turn) = turn()?;
    if let Some(w) = blocked(exp) { return Err(e5(w)); } // 브라우저를 켜고 1분 기다리기 전에
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let tmp = Tmp(std::env::temp_dir().join(format!("pas_pdf_{}_{}.html", std::process::id(), stamp)));
    std::fs::write(&tmp.0, html).map_err(|e| e5(crate::fsname::why(&e, &tmp.0)))?;
    let mut sub = format!("출력_{}", stamp);
    for i in 2.. { if !exp.join(&sub).exists() { break; } sub = format!("출력_{}_{}", stamp, i); }
    let file = format!("{}.pdf", clean(name));
    let folder = exp.join(&sub);
    let mut job = crate::export::Job { html: tmp.0.clone(), range: "all".into(), pdf: Some(folder.join(&file)), png: None, engine: "auto".into(), compare: true, dpi: 96.0, jpg: false,
        pages: None, sheet_mm: mm, wait_ms: 60_000, title: name.into() };
    let r = with_ctl(c.clone(), || crate::export::export(&job).or_else(|e| {
        // Edge가 안 되면 Chrome으로 한 번 더
        if c.stopped() || !matches!(crate::export::find_browser("auto"), Some((_, "edge"))) || crate::export::find_browser("chrome").is_none() { return Err(e); }
        crate::winsys::note(&format!("Edge로 만들지 못해 Chrome으로 다시 합니다: {}", e));
        job.engine = "chrome".into();
        crate::export::export(&job).map_err(|f| format!("Edge: {} / Chrome: {}", e, f))
    })).and_then(|r| if r["인쇄모드"].as_bool() == Some(true) { Ok(r) } else { Err("페이지를 다 그리지 못했습니다".into()) });
    let r = match r {
        Ok(r) => r,
        // 취소 · 실패면 반쪽 파일을 남기지 않음 (방금 만든 폴더의 그 파일만)
        Err(e) => {
            let _ = std::fs::remove_file(folder.join(&file)); let _ = std::fs::remove_dir(&folder);
            if c.stopped() { return Err((499, STOPPED.into())); }
            if let Some(w) = blocked(exp) { return Err(e5(w)); }
            crate::winsys::note(&format!("인쇄용 PDF를 만들지 못했습니다: {}", e)); // 자세한 까닭은 검은 창에만
            return Err(e5(if e.contains("찾지 못했습니다") { "Edge나 Chrome을 찾지 못했습니다. 둘 가운데 하나를 설치한 뒤 다시 눌러 주세요".into() } else if e.starts_with("페이지를") { e } else { format!("브라우저가 PDF로 바꾸지 못했습니다. 까닭: {}", e.chars().take(300).collect::<String>()) }));
        }
    };
    let size = std::fs::metadata(folder.join(&file)).map(|m| m.len()).unwrap_or(0);
    let done = r["쪽비교"].as_array().map(|a| !a.is_empty() && a.iter().all(|x| x["다른비율"].is_number())).unwrap_or(false);
    crate::winsys::note(&format!("인쇄용 PDF를 저장했습니다: {}", folder.join(&file).display()));
    Ok(json!({"파일": format!("{}/{}", sub, file), "보임": format!("{}\\{}\\{}", dir, sub, file), "쪽수": r["쪽수"], "크기": size, "쪽비교": r["쪽비교"], "확인필요": r["확인필요"], "비교함": done, "알림": r["알림"]}))
}

/// 만든 PDF(또는 그 폴더)를 PC의 기본 프로그램으로 엶
pub fn open(p: &Path, folder: bool) -> std::io::Result<()> {
    if folder { return crate::winsys::reveal(p); }
    std::process::Command::new(if cfg!(windows) { "explorer.exe" } else { "xdg-open" }).arg(p).spawn().map(|_| ())
}
#[cfg(test)]
mod tests {
    #[test]
    fn file_name_is_safe() {
        assert_eq!(super::clean("a/b:c"), "a_b_c");
        assert_eq!(super::clean(" .. "), "포트폴리오");
        assert_eq!(super::clean("내 문서"), "내 문서");
        assert_eq!(super::clean("con"), "_con");
    }
}
