//! 연결 파일 만들기 — 화면의 「내보내기」와 명령줄이 같이 씀
use super::{idml, pdf, pptx, scene, svg, Scene};
use crate::pdfjob::{blocked, clean, turn, Tmp};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const KINDS: [&str; 3] = ["pptx", "idml", "svg"];
/// 장면 → PDF 파일 하나, 또는 그 PDF를 페이지마다 그림으로. 돌려줌: (파일들, 알릴 말)
pub fn paint(s: &Scene, kind: &str, to: &Path, set: &Value) -> Result<(Vec<PathBuf>, Vec<String>), String> {
    if let Some(d) = to.parent() { std::fs::create_dir_all(d).map_err(|e| crate::fsname::why(&e, d))?; }
    let put = |p: &Path, b: &[u8]| std::fs::write(p, b).map_err(|e| crate::fsname::why(&e, p));
    if kind != "png" { let (b, notes) = pdf::write(s, set)?; crate::cdp::step("만든 파일을 확인하는 중", 0, 0)?; let b = pdf::check(b, s, set)?; crate::cdp::step("파일로 쓰는 중", 0, 0)?; put(to, &b)?; return Ok((vec![to.to_path_buf()], notes)); }
    let mut o = set.clone(); if o.is_object() { o["해상도"] = json!(0); } let (b, notes) = pdf::write(s, &o)?;
    let dpi = set["해상도"].as_f64().filter(|d| *d > 0.0).unwrap_or(200.0); let stem = to.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(); let mut out = vec![];
    crate::pdfr::each_png(b, dpi, |i, n, g| { crate::cdp::step(&format!("그림으로 바꾸는 중 {}/{}", i + 1, n), i + 1, n)?; let p = if n == 1 { to.to_path_buf() } else { to.with_file_name(format!("{}_{:02}.png", stem, i + 1)) }; put(&p, &g)?; out.push(p); Ok(()) })?;
    Ok((out, notes))
}
/// 물건 목록 → 파일들. pptx · idml은 파일 하나, svg는 페이지마다 하나(이름 뒤에 _01)
pub fn save(s: &Scene, kind: &str, to: &Path) -> Result<Vec<PathBuf>, String> {
    if let Some(d) = to.parent() { std::fs::create_dir_all(d).map_err(|e| crate::fsname::why(&e, d))?; }
    let put = |p: &Path, b: &[u8]| std::fs::write(p, b).map_err(|e| crate::fsname::why(&e, p));
    match kind {
        "pptx" => put(to, &pptx::write(s)?)?,
        "idml" => put(to, &idml::write(s)?)?,
        "svg" => {
            if s.pages.len() == 1 { put(to, svg::page(s, 0).as_bytes())?; } else {
                let stem = to.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(); let mut o = vec![];
                for i in 0..s.pages.len() { let p = to.with_file_name(format!("{}_{:02}.svg", stem, i + 1)); put(&p, svg::page(s, i).as_bytes())?; o.push(p); }
                return Ok(o);
            }
        }
        _ => return Err("형식은 pptx · idml · svg 가운데 하나입니다".into()),
    }
    Ok(vec![to.to_path_buf()])
}
/// 옮기면서 달라지는 것 (사람에게 알릴 말)
fn notes(s: &Scene, kind: &str) -> Vec<String> {
    let mut o = vec![]; let has = |g: &dyn Fn(&Value) -> bool| s.pages.iter().flat_map(|p| super::arr(&p["items"])).any(g);
    if s.pics.iter().any(|p| p.is_none()) { o.push("읽지 못한 그림이 있어 빠졌습니다".into()); }
    let out: u64 = s.pages.iter().filter_map(|p| p["out"].as_u64()).sum(); if out > 0 { o.push(format!("용지 밖으로 완전히 나간 것 {}개는 빼고 넣었습니다", out)); }
    if has(&|v| v["t"] == "i" && { let c = super::arr(&v["clip"]); let g = |k: &str| super::f(&v[k]); c.len() == 4 && (super::f(&c[2]) < g("w") * 0.99 || super::f(&c[3]) < g("h") * 0.99) }) { o.push("그림에서 잘라 낸 부분도 파일 안의 원본에 들어 있습니다. 보이면 안 되는 것이 있으면 PDF로 내보내 주세요".into()); }
    if kind == "idml" && has(&|v| v["f"]["pt"].is_object()) { o.push("빗금 무늬는 인디자인에 같은 것이 없어 옅은 색으로 넣었습니다".into()); }
    let mut fonts: Vec<&str> = s.pages.iter().flat_map(|p| super::arr(&p["items"])).flat_map(|i| super::arr(&i["ps"]).iter().chain(super::arr(&i["cells"]).iter().flat_map(|c| super::arr(&c["ps"])))).flat_map(super::arr).map(|r| super::st(&r["f"])).filter(|f| !f.is_empty()).collect();
    fonts.sort(); fonts.dedup(); if !fonts.is_empty() { o.push(format!("여는 PC에 이 글꼴이 있어야 같은 모양입니다: {}", fonts.into_iter().take(6).collect::<Vec<_>>().join(", "))); }
    o
}
/// 화면이 이미 읽은 물건 목록 → 장면. 첫 줄 = 페이지들(JSON), 다음 줄마다 그림 하나(data 주소, 빈 줄 = 못 읽음)
fn read(body: &[u8], title: &str, kind: &str) -> Result<Scene, String> {
    let t = std::str::from_utf8(body).map_err(|_| "화면이 넘긴 페이지를 읽지 못했습니다")?;
    let mut l = t.split('\n');
    let mut pages: Vec<Value> = l.next().and_then(|x| serde_json::from_str(x).ok()).ok_or("화면이 넘긴 페이지를 읽지 못했습니다")?;
    let draw = kind == "pdf";
    if pages.is_empty() || pages.iter().any(|p| !p["items"].is_array()) { return Err("내보낼 페이지가 없습니다".into()); }
    if pages.iter().any(|p| (p["pdf"] == 1) != draw) { return Err("화면이 넘긴 페이지의 방식이 다릅니다".into()); }
    for p in pages.iter_mut().filter(|_| !draw) { super::trim(p); if kind != "svg" { super::tidy(p); } }
    Ok(Scene { title: title.into(), pages, pics: l.map(super::pic).collect() })
}
/// 연결 파일을 내보내기 폴더의 새 폴더에. live = 화면이 페이지를 이미 읽어 넘김(브라우저를 따로 켜지 않음), 아니면 HTML을 화면 없는 브라우저로 그림
pub fn make(exp: &Path, dir: &str, name: &str, kind: &str, live: bool, set: &str, html: &[u8]) -> Result<Value, (u16, String)> {
    let e5 = |e: String| (500u16, e);
    let draw = kind == "pdf" || kind == "png"; let how = if draw { "pdf" } else { kind };
    let set: Value = if set.is_empty() { json!({}) } else { serde_json::from_str(set).map_err(|_| (400u16, "출력 설정을 읽지 못했습니다".to_string()))? };
    if !draw && !KINDS.contains(&kind) { return Err((400, "모르는 형식입니다".into())); }
    if html.len() < 30 { return Err((400, "내보낼 페이지가 없습니다".into())); }
    let (c, _turn) = turn()?;
    if let Some(w) = blocked(exp) { return Err(e5(w)); }
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let mut sub = format!("출력_{}", stamp); for i in 2.. { if !exp.join(&sub).exists() { break; } sub = format!("출력_{}_{}", stamp, i); }
    let to = exp.join(&sub).join(format!("{}.{}", clean(name), kind));
    let r = crate::cdp::with_ctl(c.clone(), || {
        let s = if live { read(html, name, how)? } else {
            let tmp = Tmp(std::env::temp_dir().join(format!("pas_link_{}_{}.html", std::process::id(), stamp)));
            std::fs::write(&tmp.0, html).map_err(|e| crate::fsname::why(&e, &tmp.0))?;
            scene(&tmp.0, "all", name, how, 60_000)?
        };
        crate::cdp::step("파일로 쓰는 중", 0, 0)?;
        let (f, n) = if draw { paint(&s, kind, &to, &set)? } else { let f = save(&s, kind, &to)?; let n = notes(&s, kind); (f, n) }; Ok::<_, String>((s, f, n))
    });
    let (s, files, say) = r.map_err(|e| {
        if let Some(d) = to.parent() { let _ = std::fs::remove_dir_all(d); } // 반쪽 파일을 남기지 않음 (방금 만든 폴더)
        if c.stopped() { return (499, crate::cdp::STOPPED.to_string()); }
        crate::winsys::note(&format!("{} 파일을 만들지 못했습니다: {}", kind, e));
        e5(if e.contains("찾지 못했습니다") { "Edge나 Chrome을 찾지 못했습니다. 둘 가운데 하나를 설치한 뒤 다시 눌러 주세요".into() } else { e })
    })?;
    let size: u64 = files.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
    let file = files[0].file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    crate::winsys::note(&format!("{} 파일을 저장했습니다: {}", kind, files[0].display()));
    let mut o = json!({"파일": format!("{}/{}", sub, file), "보임": format!("{}\\{}\\{}", dir, sub, file), "쪽수": s.pages.len(), "크기": size, "파일수": files.len(), "화면에서": live, "알림": say});
    if draw { o["출력"] = set; o["검사함"] = json!(true); o["쪽비교"] = json!([]); o["확인필요"] = json!([]); }
    Ok(o)
}
/// 명령줄: 여러 형식을 한 번에. outs = (형식, 놓을 자리). 돌려줌: (한 일, 만들지 못한 것)
pub fn cli(html: &Path, range: &str, title: &str, outs: &[(&str, PathBuf)], wait_ms: u64) -> (String, Vec<String>) {
    let mut say = String::new(); let mut bad = vec![]; let mut got: [Option<Scene>; 2] = [None, None];
    for (k, to) in outs {
        // 하나가 안 되어도 나머지는 만듦
        let i = (*k == "svg") as usize; if got[i].is_none() { match scene(html, range, title, ["", "svg"][i], wait_ms) { Ok(s) => got[i] = Some(s), Err(e) => { bad.push(format!("{}: {}", k, e)); continue; } } }
        let Some(s) = got[i].as_ref() else { continue }; let f = match save(s, k, to) { Ok(f) => f, Err(e) => { bad.push(format!("{}: {}", k, e)); continue; } };
        say += &format!("{}: {} ({}페이지{})\n", k, f[0].display(), s.pages.len(), if f.len() > 1 { format!(" · 파일 {}개", f.len()) } else { String::new() });
        for t in notes(s, k) { say += &format!("  · {}\n", t); }
    }
    (say, bad)
}
