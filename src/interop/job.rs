//! 연결 파일 만들기 — 화면의 「내보내기」와 명령줄이 같이 씀
use super::{idml, pptx, scene, svg, Scene};
use crate::pdfjob::{blocked, clean, turn, Tmp};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const KINDS: [&str; 3] = ["pptx", "idml", "svg"];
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
    if kind == "idml" && has(&|v| v["f"]["pt"].is_object()) { o.push("빗금 무늬는 인디자인에 같은 것이 없어 옅은 색으로 넣었습니다".into()); }
    let mut fonts: Vec<&str> = s.pages.iter().flat_map(|p| super::arr(&p["items"])).flat_map(|i| super::arr(&i["ps"]).iter().chain(super::arr(&i["cells"]).iter().flat_map(|c| super::arr(&c["ps"])))).flat_map(super::arr).map(|r| super::st(&r["f"])).filter(|f| !f.is_empty()).collect();
    fonts.sort(); fonts.dedup(); if !fonts.is_empty() { o.push(format!("여는 PC에 이 글꼴이 있어야 같은 모양입니다: {}", fonts.into_iter().take(6).collect::<Vec<_>>().join(", "))); }
    o
}
/// 화면이 이미 읽은 물건 목록 → 장면. 첫 줄 = 페이지들(JSON), 다음 줄마다 그림 하나(data 주소, 빈 줄 = 못 읽음)
fn read(body: &[u8], title: &str, lines: bool) -> Result<Scene, String> {
    let t = std::str::from_utf8(body).map_err(|_| "화면이 넘긴 페이지를 읽지 못했습니다")?;
    let mut l = t.split('\n');
    let mut pages: Vec<Value> = l.next().and_then(|x| serde_json::from_str(x).ok()).ok_or("화면이 넘긴 페이지를 읽지 못했습니다")?;
    if pages.is_empty() || pages.iter().any(|p| !p["items"].is_array()) { return Err("내보낼 페이지가 없습니다".into()); }
    for p in &mut pages { super::trim(p); if !lines { super::tidy(p); } }
    Ok(Scene { title: title.into(), pages, pics: l.map(super::pic).collect() })
}
/// 연결 파일을 내보내기 폴더의 새 폴더에. live = 화면이 페이지를 이미 읽어 넘김(브라우저를 따로 켜지 않음), 아니면 HTML을 화면 없는 브라우저로 그림
pub fn make(exp: &Path, dir: &str, name: &str, kind: &str, live: bool, html: &[u8]) -> Result<Value, (u16, String)> {
    let e5 = |e: String| (500u16, e);
    if !KINDS.contains(&kind) { return Err((400, "모르는 형식입니다".into())); }
    if html.len() < 30 { return Err((400, "내보낼 페이지가 없습니다".into())); }
    let (c, _turn) = turn()?;
    if let Some(w) = blocked(exp) { return Err(e5(w)); }
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let mut sub = format!("출력_{}", stamp); for i in 2.. { if !exp.join(&sub).exists() { break; } sub = format!("출력_{}_{}", stamp, i); }
    let to = exp.join(&sub).join(format!("{}.{}", clean(name), kind));
    let r = crate::cdp::with_ctl(c.clone(), || {
        let s = if live { read(html, name, kind == "svg")? } else {
            let tmp = Tmp(std::env::temp_dir().join(format!("pas_link_{}_{}.html", std::process::id(), stamp)));
            std::fs::write(&tmp.0, html).map_err(|e| crate::fsname::why(&e, &tmp.0))?;
            scene(&tmp.0, "all", name, kind == "svg", 60_000)?
        };
        crate::cdp::step("파일로 쓰는 중", 0, 0)?;
        let f = save(&s, kind, &to)?; Ok::<_, String>((s, f))
    });
    let (s, files) = r.map_err(|e| {
        if c.stopped() { return (499, crate::cdp::STOPPED.to_string()); }
        crate::winsys::note(&format!("{} 파일을 만들지 못했습니다: {}", kind, e));
        e5(if e.contains("찾지 못했습니다") { "Edge나 Chrome을 찾지 못했습니다. 둘 가운데 하나를 설치한 뒤 다시 눌러 주세요".into() } else { e })
    })?;
    let size: u64 = files.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
    let file = files[0].file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    crate::winsys::note(&format!("{} 파일을 저장했습니다: {}", kind, files[0].display()));
    Ok(json!({"파일": format!("{}/{}", sub, file), "보임": format!("{}\\{}\\{}", dir, sub, file), "쪽수": s.pages.len(), "크기": size, "파일수": files.len(), "화면에서": live, "알림": notes(&s, kind)}))
}
/// 명령줄: 여러 형식을 한 번에. outs = (형식, 놓을 자리)
pub fn cli(html: &Path, range: &str, title: &str, outs: &[(&str, PathBuf)], wait_ms: u64) -> Result<String, String> {
    let mut say = String::new(); let mut got: [Option<Scene>; 2] = [None, None];
    for (k, to) in outs {
        let i = (*k == "svg") as usize; if got[i].is_none() { got[i] = Some(scene(html, range, title, i == 1, wait_ms)?); }
        let s = got[i].as_ref().ok_or("장면 없음")?; let f = save(s, k, to)?;
        say += &format!("{}: {} ({}페이지{})\n", k, f[0].display(), s.pages.len(), if f.len() > 1 { format!(" · 파일 {}개", f.len()) } else { String::new() });
        for t in notes(s, k) { say += &format!("  · {}\n", t); }
    }
    Ok(say)
}
