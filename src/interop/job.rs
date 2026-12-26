//! 연결 파일 만들기 — 화면의 「내보내기」와 명령줄이 같이 씀
use super::{crop::crop, idml, pdf, pptx, scene, svg, Scene, Spool};
use crate::pdfjob::{blocked, clean, turn, Tmp};
use serde_json::{json, Value};
use std::io::BufRead;
use std::path::{Path, PathBuf};

pub const KINDS: [&str; 3] = ["pptx", "idml", "svg"];
/// 임시 파일을 읽지 못했으면 빈 그림이 든 파일을 남기지 않고 멈춤
fn whole(made: Vec<PathBuf>) -> Result<Vec<PathBuf>, String> { super::spool::lost().map_err(|e| { for p in &made { let _ = std::fs::remove_file(p); } e })?; Ok(made) }
/// 장면 → PDF 파일 하나, 또는 그 PDF를 페이지마다 그림으로. 돌려줌: (파일들, 알릴 말)
pub fn paint(s: &Scene, kind: &str, to: &Path, set: &Value) -> Result<(Vec<PathBuf>, Vec<String>), String> {
    if let Some(d) = to.parent() { std::fs::create_dir_all(d).map_err(|e| crate::fsname::why(&e, d))?; }
    let put = |p: &Path, b: &[u8]| std::fs::write(p, b).map_err(|e| crate::fsname::why(&e, p));
    if kind != "png" { let f = std::fs::File::create(to).map_err(|e| crate::fsname::why(&e, to))?; let notes = { let mut w = std::io::BufWriter::with_capacity(1 << 18, f); pdf::write_to(s, set, &mut w)? }; whole(vec![to.to_path_buf()])?; crate::cdp::step("만든 파일을 확인하는 중", 0, 0)?; pdf::check_file(to, s, set)?; crate::cdp::step("다 만드는 중", 0, 0)?; return Ok((vec![to.to_path_buf()], notes)); }
    let mut o = set.clone(); if o.is_object() { o["해상도"] = json!(0); } let (b, notes) = pdf::write(s, &o)?; whole(vec![])?;
    let dpi = set["해상도"].as_f64().filter(|d| *d > 0.0).unwrap_or(200.0); let stem = to.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(); let mut out = vec![];
    crate::pdfr::each_png(b, dpi, |i, n, g| { crate::cdp::step(&format!("그림으로 바꾸는 중 {}/{}", i + 1, n), i + 1, n)?; let p = if n == 1 { to.to_path_buf() } else { to.with_file_name(format!("{}_{:02}.png", stem, i + 1)) }; put(&p, &g)?; out.push(p); Ok(()) })?;
    Ok((out, notes))
}
/// 물건 목록 → 파일들. pptx · idml은 파일 하나, svg는 페이지마다 하나(이름 뒤에 _01)
pub fn save(s: &Scene, kind: &str, to: &Path) -> Result<Vec<PathBuf>, String> {
    if let Some(d) = to.parent() { std::fs::create_dir_all(d).map_err(|e| crate::fsname::why(&e, d))?; }
    let put = |p: &Path, b: &[u8]| std::fs::write(p, b).map_err(|e| crate::fsname::why(&e, p));
    match kind {
        "pptx" | "idml" => {
            let f = std::fs::File::create(to).map_err(|e| crate::fsname::why(&e, to))?; let mut w = std::io::BufWriter::with_capacity(1 << 18, f); let r = if kind == "pptx" { pptx::write(s, &mut w) } else { idml::write(s, &mut w) };
            if let Err(e) = r { drop(w); let _ = std::fs::remove_file(to); return Err(e); } // 반쪽 파일을 남기지 않음
        }
        "svg" => {
            if s.pages.len() == 1 { put(to, svg::page(s, 0).as_bytes())?; } else {
                let stem = to.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(); let mut o = vec![];
                for i in 0..s.pages.len() { let p = to.with_file_name(format!("{}_{:02}.svg", stem, i + 1)); put(&p, svg::page(s, i).as_bytes())?; o.push(p); }
                return whole(o);
            }
        }
        _ => return Err("형식은 pptx · idml · svg 가운데 하나입니다".into()),
    }
    whole(vec![to.to_path_buf()])
}
/// 옮기면서 달라지는 것 (사람에게 알릴 말). left = 자르지 못한 그림 수, 원본도 넣기로 했으면 None
fn notes(s: &Scene, kind: &str, left: Option<usize>) -> Vec<String> {
    let mut o = vec![]; let has = |g: &dyn Fn(&Value) -> bool| s.pages.iter().flat_map(|p| super::arr(&p["items"])).any(g);
    if s.pics.iter().any(|p| p.is_none()) { o.push("읽지 못한 그림이 있어 빠졌습니다".into()); }
    let out: u64 = s.pages.iter().filter_map(|p| p["out"].as_u64()).sum(); if out > 0 { o.push(format!("용지 밖으로 완전히 나간 것 {}개는 빼고 넣었습니다", out)); }
    let cut = has(&|v| v["t"] == "i" && { let c = super::arr(&v["clip"]); let g = |k: &str| super::f(&v[k]); c.len() == 4 && (super::f(&c[2]) < g("w") * 0.99 || super::f(&c[3]) < g("h") * 0.99) });
    if left.is_none() && cut { o.push("그림에서 잘라 낸 부분도 파일 안의 원본에 들어 있습니다. 보이면 안 되는 것이 있으면 「자른 그림의 원본도 넣기」를 끄고 다시 만들어 주세요".into()); }
    if let Some(n) = left.filter(|n| *n > 0) { o.push(format!("그림 {}개는 자르지 못해 원본이 그대로 들어 있습니다. 잘라 낸 부분도 파일 안에 있습니다", n)); }
    let n = super::crop::hidden_text(s); if n > 0 { o.push(format!("칸이나 용지 끝에서 잘린 글 칸 {}개는 고칠 수 있게 글 전체를 넣었습니다. 안 보이던 글도 파일에 들어 있습니다", n)); }
    if kind == "idml" && has(&|v| v["f"]["pt"].is_object()) { o.push("빗금 무늬는 인디자인에 같은 것이 없어 옅은 색으로 넣었습니다".into()); }
    let mut fonts: Vec<&str> = s.pages.iter().flat_map(|p| super::arr(&p["items"])).flat_map(|i| super::arr(&i["ps"]).iter().chain(super::arr(&i["cells"]).iter().flat_map(|c| super::arr(&c["ps"])))).flat_map(super::arr).map(|r| super::st(&r["f"])).filter(|f| !f.is_empty()).collect();
    fonts.sort(); fonts.dedup(); if !fonts.is_empty() { o.push(format!("여는 PC에 이 글꼴이 있어야 같은 모양입니다: {}", fonts.into_iter().take(6).collect::<Vec<_>>().join(", "))); }
    o
}
/// 화면이 이미 읽은 물건 목록 → 장면. 첫 줄 = 페이지들(JSON), 다음 줄마다 그림 하나(data 주소, 빈 줄 = 못 읽음)
/// 몸을 한 줄씩 읽음: 그림은 오는 대로 풀어 임시 파일에 두므로 300장이어도 메모리에 쌓이지 않음
fn read(body: &mut dyn BufRead, title: &str, kind: &str) -> Result<Scene, String> {
    let cut = "화면이 넘긴 페이지를 읽지 못했습니다"; let mut b = vec![];
    let mut line = |b: &mut Vec<u8>| -> Result<bool, String> { b.clear(); body.read_until(b'\n', b).map_err(|_| cut)?; let more = b.last() == Some(&b'\n'); if more { b.pop(); } Ok(more) };
    let mut more = line(&mut b)?; let mut pages: Vec<Value> = serde_json::from_slice(&b).map_err(|_| cut)?;
    let draw = kind == "pdf";
    if pages.is_empty() || pages.iter().any(|p| !p["items"].is_array()) { return Err("내보낼 페이지가 없습니다".into()); }
    if pages.iter().any(|p| (p["pdf"] == 1) != draw) { return Err("화면이 넘긴 페이지의 방식이 다릅니다".into()); }
    for p in pages.iter_mut().filter(|_| !draw) { super::trim(p); if kind != "svg" { super::tidy(p); } }
    let n = pages.iter().flat_map(|p| super::arr(&p["items"])).filter(|o| o["t"] == "i").filter_map(|o| o["n"].as_u64()).max().map_or(0, |n| n as usize + 1);
    let (at, mut pics) = (Spool::new(), vec![]);
    while more { more = line(&mut b)?; crate::cdp::step(&format!("그림 받는 중 {}/{}", pics.len() + 1, n.max(pics.len() + 1)), pics.len() + 1, n)?; pics.push(std::str::from_utf8(&b).ok().and_then(super::pic).map(|p| p.put_away(&at))); }
    Ok(Scene { title: title.into(), pages, pics })
}
/// 연결 파일을 내보내기 폴더의 새 폴더에. live = 화면이 페이지를 이미 읽어 넘김(브라우저를 따로 켜지 않음), 아니면 HTML을 화면 없는 브라우저로 그림
pub fn make(exp: &Path, dir: &str, name: &str, kind: &str, live: bool, set: &str, html: &mut dyn BufRead) -> Result<Value, (u16, String)> {
    let e5 = |e: String| (500u16, e);
    let draw = kind == "pdf" || kind == "png"; let how = if draw { "pdf" } else { kind };
    let set: Value = if set.is_empty() { json!({}) } else { serde_json::from_str(set).map_err(|_| (400u16, "출력 설정을 읽지 못했습니다".to_string()))? };
    if !draw && !KINDS.contains(&kind) { return Err((400, "모르는 형식입니다".into())); }
    let (c, _turn) = turn()?;
    if let Some(w) = blocked(exp) { return Err(e5(w)); }
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let mut sub = format!("출력_{}", stamp); for i in 2.. { if !exp.join(&sub).exists() { break; } sub = format!("출력_{}_{}", stamp, i); }
    let to = exp.join(&sub).join(format!("{}.{}", clean(name), kind));
    let _ = super::spool::lost(); // 앞의 만들기가 중간에 멈추며 남긴 것은 지움
    let r = crate::cdp::with_ctl(c.clone(), || {
        let mut s = if live { read(html, name, how)? } else {
            let tmp = Tmp(std::env::temp_dir().join(format!("pas_link_{}_{}.html", std::process::id(), stamp)));
            let n = std::fs::File::create(&tmp.0).and_then(|mut f| std::io::copy(html, &mut f)).map_err(|e| crate::fsname::why(&e, &tmp.0))?; if n < 30 { return Err("내보낼 페이지가 없습니다".into()); }
            scene(&tmp.0, "all", name, how, 60_000)?
        };
        let left = if draw || set["원본그림"] == true { None } else { Some(crop(&mut s, kind == "svg")?) }; super::spool::lost()?;
        crate::cdp::step("파일로 쓰는 중", 0, 0)?;
        let (f, n) = if draw { paint(&s, kind, &to, &set)? } else { let f = save(&s, kind, &to)?; let n = notes(&s, kind, left); (f, n) }; Ok::<_, String>((s, f, n))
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
/// 명령줄: 여러 형식을 한 번에. outs = (형식, 놓을 자리). keep = 자른 그림의 원본도 넣음. 돌려줌: (한 일, 만들지 못한 것)
pub fn cli(html: &Path, range: &str, title: &str, outs: &[(&str, PathBuf)], keep: bool, wait_ms: u64) -> (String, Vec<String>) {
    let mut say = String::new(); let mut bad = vec![]; let mut got: [Option<(Scene, Option<usize>)>; 2] = [None, None];
    for (k, to) in outs {
        let _ = super::spool::lost();
        // 하나가 안 되어도 나머지는 만듦
        let i = (*k == "svg") as usize; if got[i].is_none() { match scene(html, range, title, ["", "svg"][i], wait_ms).and_then(|mut s| { let n = if keep { None } else { Some(crop(&mut s, i == 1)?) }; super::spool::lost()?; Ok((s, n)) }) { Ok(s) => got[i] = Some(s), Err(e) => { bad.push(format!("{}: {}", k, e)); continue; } } }
        let Some((s, left)) = got[i].as_ref() else { continue }; let f = match save(s, k, to) { Ok(f) => f, Err(e) => { bad.push(format!("{}: {}", k, e)); continue; } };
        say += &format!("{}: {} ({}페이지{})\n", k, f[0].display(), s.pages.len(), if f.len() > 1 { format!(" · 파일 {}개", f.len()) } else { String::new() });
        for t in notes(s, k, *left) { say += &format!("  · {}\n", t); }
    }
    (say, bad)
}
#[cfg(test)]
mod tests {
    use super::*;
    /// 한 줄씩 읽어도 그림 차례가 밀리지 않고(빈 줄 = 못 읽은 그림, 맨 끝 빈 줄까지), 중간에 끊기면 반쪽으로 만들지 않음
    #[test] fn pictures_keep_their_places() {
        let mut g = std::io::Cursor::new(vec![]); image::RgbImage::from_fn(9, 6, |x, y| image::Rgb([x as u8 * 20, y as u8 * 30, 7])).write_to(&mut g, image::ImageFormat::Png).unwrap();
        let u = format!("data:image/png;base64,{}", pas_core::b64::encode(g.get_ref())); let pages = r#"[{"w":10,"h":10,"pdf":1,"items":[{"t":"i","n":3}]}]"#;
        let s = read(&mut format!("{pages}\n{u}\n\n{u}\n").as_bytes(), "가", "pdf").unwrap();
        assert_eq!(s.pics.iter().map(|p| p.is_some()).collect::<Vec<_>>(), [true, false, true, false]); assert!(s.pics.iter().flatten().all(|p| matches!(p.data, super::super::Raw::Disk(..)) && image::load_from_memory(&p.data.get()).unwrap().width() == 9));
        assert_eq!(read(&mut pages.as_bytes(), "가", "pdf").unwrap().pics.len(), 0);
        struct Cut(&'static [u8]); impl std::io::Read for Cut { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { if self.0.is_empty() { return Err(std::io::ErrorKind::UnexpectedEof.into()); } std::io::Read::read(&mut self.0, b) } }
        assert!(read(&mut std::io::BufReader::new(Cut(b"[{\"w\":10,\"h\":10,\"pdf\":1,\"items\":[]}]\ndata:image/png;base64,iVBO")), "가", "pdf").is_err());
    }
}
