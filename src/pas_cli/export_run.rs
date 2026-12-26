//! `pas 출력` 명령 (뽑는 본체는 공용 pas_tools::export — 화면 · AI 도구와 같이 씀, v2.6.20)
pub use pas_tools::export::*;
use std::collections::HashMap;
use std::path::PathBuf;

/// 범위 글 → (인쇄 모드에 넘길 범위, 페이지 1부터). 없는 페이지 · 묶음은 까닭을 돌려줌
pub fn pick(d: &pas_core::PasDoc, range: &str) -> Result<(String, Vec<usize>), String> {
    let v = pas_core::range::pages(d.plan(), d.info(), range)?;
    Ok((if range.trim() == "all" { "all".into() } else { pas_core::range::as_pages(&v) }, v.iter().map(|p| p + 1).collect()))
}

/// pas 출력
pub fn run(pos: &[String], opt: &HashMap<String, String>, flags: &[String]) -> Result<(), String> {
    let input = PathBuf::from(pos.first().ok_or("문서나 시안 HTML을 주세요: pas 출력 <문서> --pdf <파일.pdf>")?);
    let range = opt.get("범위").or(opt.get("range")).cloned().unwrap_or("all".into());
    let pdf = opt.get("pdf").map(PathBuf::from);
    let png = opt.get("png").map(PathBuf::from);
    let link: Vec<(&str, PathBuf)> = pas_tools::interop::job::KINDS.iter().filter_map(|k| opt.get(*k).map(|v| (*k, crate::fresh_path(PathBuf::from(v))))).collect();
    if pdf.is_none() && png.is_none() && link.is_empty() { return Err("--pdf <파일.pdf> · --pptx <파일> · --idml <파일> · --svg <파일> · --png <폴더> 가운데 하나를 주세요".into()); }
    let low = input.to_string_lossy().to_lowercase();
    let (html, range, pages, mm) = if low.ends_with(".html") || low.ends_with(".htm") {
        let mm = sheet_mm_from_html(&input);
        (input.clone(), range, None, mm)
    } else {
        let d = crate::read_doc(&input)?;
        let (range, pages) = pick(&d, &range)?; // 시안을 만들기 전에 (없는 페이지 · 묶음이면 여기서 멈춤)
        let o = crate::build_sian(&input, opt.get("자료소스").cloned(), opt.get("작업소스").cloned(), opt.get("결과").cloned(), None)?;
        println!("시안을 만들었습니다: {}", o.html.display());
        let g = d.pan_eff();
        (o.html, range, Some(pages), (g["w"].as_f64().unwrap_or(297.0), g["h"].as_f64().unwrap_or(210.0)))
    };
    let wait = opt.get("대기").and_then(|d| d.parse::<f64>().ok()).map(|s| (s * 1000.0) as u64).unwrap_or(20_000);
    let title = input.file_name().map(|n| pas_core::docname::stem(&n.to_string_lossy()).to_string()).unwrap_or_default();
    let (say, bad) = pas_tools::interop::job::cli(&html, &range, &title, &link, flags.iter().any(|f| f == "원본그림"), wait); print!("{}", say);
    let end = || if bad.is_empty() { Ok(()) } else { Err(format!("만들지 못한 형식이 있습니다. {}", bad.join(" · "))) };
    if pdf.is_none() && png.is_none() { return end(); }
    let pdf = match pdf { Some(p) => Some(crate::fresh_path(p)), None => None };
    let job = Job { html, range, pdf, png, engine: opt.get("엔진").or(opt.get("engine")).cloned().unwrap_or("auto".into()),
        compare: !flags.iter().any(|f| f == "비교끔") && opt.get("비교").map(|v| v != "끔").unwrap_or(true) && !flags.iter().any(|f| f == "no-compare"),
        dpi: opt.get("dpi").and_then(|d| d.parse().ok()).unwrap_or(110.0), pages, sheet_mm: mm, jpg: opt.get("형식").map(|f| f == "jpg").unwrap_or(false),
        wait_ms: wait, title };
    let r = export(&job)?;
    if flags.iter().any(|f| f == "json") { println!("{}", serde_json::to_string_pretty(&r).unwrap()); } else { print!("{}", report_text(&r)); }
    end()
}
