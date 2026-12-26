//! v2.6.26 다른 프로그램과 연결 — 파워포인트(pptx) · 인디자인(idml) · 일러스트레이터(svg)로 내보내고, 그 파일들과 PDF를 들여옴.
//! 가운데에 「물건 목록」 하나를 둠: 페이지마다 글 · 그림 · 네모 · 도형 · 표를 px(1/96인치)로 적은 것.
//!   내보내기 = 그려진 화면 → 물건 목록(walk.js) → 형식마다의 쓰기   /   들여오기 = 형식마다의 읽기 → 물건 목록 → 새 PAS 문서
//! 형식의 짜임은 공개 규격(ECMA-376 · IDML 규격서 · SVG 1.1)만 보고 새로 짬.
mod crop;
pub mod geom;
pub mod idml;
pub mod job;
pub mod pdf;
mod pdffont;
mod pdfobj;
pub mod pptx;
mod spool;
pub mod svg;
pub mod zipx;

use serde_json::{json, Value};
pub use spool::{Raw, Spool};
use std::path::Path;
use std::time::Duration;

/// 그려진 페이지를 읽는 글 — 열려 있는 PAS 화면과 화면 없는 브라우저가 같이 씀. window.__pasLines 가 'pdf'면 보이는 그대로의 그림 차례(PDF · PNG용)
pub fn walk() -> &'static str {
    static W: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    W.get_or_init(|| miniz_oxide::inflate::decompress_to_vec(include_bytes!(concat!(env!("OUT_DIR"), "/walk.js.z"))).ok().and_then(|b| String::from_utf8(b).ok()).expect("build.rs가 눌러 담은 글"))
}
pub struct Pic { pub ext: &'static str, pub data: Raw, pub w: u32, pub h: u32 }
/// 페이지들 + 그림들
pub struct Scene { pub title: String, pub pages: Vec<Value>, pub pics: Vec<Option<Pic>> }

pub fn f(v: &Value) -> f64 { v.as_f64().unwrap_or(0.0) }
pub fn arr(v: &Value) -> &[Value] { v.as_array().map(|a| a.as_slice()).unwrap_or(&[]) }
pub fn st(v: &Value) -> &str { v.as_str().unwrap_or("") }
/// XML에 넣을 글 (쓸 수 없는 글자는 뺌)
pub fn x(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() { match c { '&' => o += "&amp;", '<' => o += "&lt;", '>' => o += "&gt;", '"' => o += "&quot;", '\t' | '\n' | '\r' => o.push(c), c if (c as u32) < 32 || c == '\u{fffe}' || c == '\u{ffff}' => {} c => o.push(c) } }
    o
}
/// 파일을 쓰지 못한 까닭 (우리가 적은 까닭이면 그대로)
fn unwritten(e: std::io::Error) -> String { if e.get_ref().is_some() { e.to_string() } else { crate::fsname::why(&e, Path::new("내보낼 파일")) } }
/// 숫자를 짧게
pub fn n(v: f64) -> String { pas_core::shapes::num(v) }

/// 그림 자료(data 주소) → 파워포인트 · 인디자인이 아는 형식(png · jpg)
pub fn pic(url: &str) -> Option<Pic> {
    let (head, body) = url.split_once(',')?;
    let raw = if head.contains(";base64") { pas_core::b64::decode(body).ok()? } else { return None };
    pic_bytes(raw)
}
/// 토막을 가려내지 못한 JPEG: 그림만 다시 저장
fn again(raw: &[u8]) -> Option<Vec<u8>> { let im = image::load_from_memory(raw).ok()?.to_rgb8(); let mut o = vec![]; image::codecs::jpeg::JpegEncoder::new_with_quality(&mut o, 93).encode_image(&im).ok()?; Some(o) }
/// JPEG에서 그림이 아닌 것(찍은 자리 · 작성자 · 카메라 · 주석 · 뒤에 붙은 것)을 떼어 냄. 화질은 그대로, 방향 값 · 색 프로파일은 남김
fn bare_jpeg(d: &[u8]) -> Option<Vec<u8>> {
    use image::ImageDecoder;
    let turn = image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(d)).ok()?.orientation().ok()?.to_exif();
    let mut o = vec![0xFF, 0xD8]; let mut i = 2;
    if turn > 1 { o.extend(b"\xFF\xE1\x00\x22Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0"); o.extend([turn, 0, 0, 0, 0, 0, 0]); }
    loop {
        while *d.get(i)? == 0xFF && *d.get(i + 1)? == 0xFF { i += 1; } let k = *d.get(i + 1)?; if d[i] != 0xFF { return None; }
        if k == 0xD9 { o.extend([0xFF, 0xD9]); return Some(o); }
        let e = i + 2 + u16::from_be_bytes([*d.get(i + 2)?, *d.get(i + 3)?]) as usize; let b = d.get(i..e)?;
        if match k { 0xE0 => b[4..].starts_with(b"JFIF\0"), 0xE2 => b[4..].starts_with(b"ICC_PROFILE\0"), 0xEE => b[4..].starts_with(b"Adobe"), 0xE1..=0xEF | 0xFE => false, _ => true } { o.extend(b); }
        i = e; if k != 0xDA { continue; }
        let a = i; while i + 1 < d.len() && !(d[i] == 0xFF && !matches!(d[i + 1], 0 | 0xD0..=0xD7 | 0xFF)) { i += 1; } o.extend(&d[a..i]);
        if i + 1 >= d.len() { o.extend([0xFF, 0xD9]); return Some(o); } // 끝이 잘린 파일
    }
}
/// PNG에서 글 · 찍은 정보 · 때를 떼어 냄
fn bare_png(d: &[u8]) -> Option<Vec<u8>> {
    let mut o = d.get(..8)?.to_vec(); let mut i = 8;
    loop { let e = i + 12 + u32::from_be_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize; let b = d.get(i..e)?; let k = &b[4..8]; if !matches!(k, b"tEXt" | b"zTXt" | b"iTXt" | b"eXIf" | b"tIME") { o.extend(b); } if k == b"IEND" { return Some(o); } i = e; }
}
impl Pic { pub fn put_away(self, at: &Option<std::sync::Arc<Spool>>) -> Pic { match at { Some(s) => Pic { data: s.keep(self.data), ..self }, None => self } } }
pub fn pic_bytes(raw: Vec<u8>) -> Option<Pic> {
    use image::ImageFormat as F;
    let k = image::guess_format(&raw).ok()?;
    let r = image::ImageReader::with_format(std::io::Cursor::new(&raw), k);
    let (w, h) = r.into_dimensions().ok()?;
    match k {
        F::Png => Some(Pic { ext: "png", data: Raw::Mem(bare_png(&raw).unwrap_or(raw)), w, h }),
        F::Jpeg => Some(Pic { ext: "jpg", data: Raw::Mem(bare_jpeg(&raw).or_else(|| again(&raw))?), w, h }),
        _ => { let im = image::load_from_memory_with_format(&raw, k).ok()?; let mut o = std::io::Cursor::new(vec![]); im.write_to(&mut o, F::Png).ok()?; Some(Pic { ext: "png", data: Raw::Mem(o.into_inner()), w, h }) }
    }
}

/// 시안 HTML을 화면 없는 브라우저로 그려 물건 목록으로. how = 읽는 방식("svg" 글을 줄마다 나눔 · "pdf" 보이는 그대로 · 나머지)
pub fn scene(html: &Path, range: &str, title: &str, how: &str, wait_ms: u64) -> Result<Scene, String> {
    use crate::{cdp, export};
    let (browser, _) = export::find_browser("auto").ok_or("Edge도 Chrome도 찾지 못했습니다")?;
    cdp::step("페이지를 그리는 중", 0, 0)?;
    let mut c = cdp::Cdp::launch(&browser)?;
    if !c.open(&format!("{}#print={}", export::file_url(html), export::frag(range)), Duration::from_millis(wait_ms.max(30_000)))? { return Err("페이지를 다 그리지 못했습니다".into()); }
    scene_in(&mut c, title, how)
}
/// 이미 다 그린 화면에서 읽음
pub fn scene_in(c: &mut crate::cdp::Cdp, title: &str, how: &str) -> Result<Scene, String> {
    use crate::cdp;
    let lines = how == "svg"; if lines { c.eval("window.__pasLines = true"); } else if how == "pdf" { c.eval("window.__pasLines = 'pdf'"); }
    let cnt = c.eval_wait(walk())?.as_u64().unwrap_or(0) as usize;
    if cnt == 0 { return Err("내보낼 페이지가 없습니다".into()); }
    let mut pages = vec![];
    for i in 0..cnt {
        cdp::step(&format!("페이지 읽는 중 {}/{}", i + 1, cnt), i + 1, cnt)?;
        let v = c.eval_wait(&format!("window.__pasWalk({})", i)).map_err(|e| format!("{}페이지를 읽지 못했습니다: {}", i + 1, e))?;
        let mut v: Value = serde_json::from_str(st(&v)).map_err(|e| format!("{}페이지를 읽지 못했습니다: {}", i + 1, e))?;
        if how != "pdf" { trim(&mut v); if !lines { tidy(&mut v); } }
        pages.push(v);
    }
    let top = pages.iter().flat_map(|p| arr(&p["items"])).filter_map(|o| o["n"].as_u64().filter(|_| o["t"] == "i")).max().map(|m| m as usize + 1).unwrap_or(0);
    let (mut pics, at) = (vec![], Spool::new()); // 그림은 임시 파일에 두고 하나씩 꺼내 씀
    for i in 0..top {
        cdp::step(&format!("그림 담는 중 {}/{}", i + 1, top), i + 1, top)?;
        pics.push(c.eval_wait(&format!("window.__pasImg({})", i)).ok().and_then(|u| pic(st(&u))).map(|p| p.put_away(&at)));
    }
    Ok(Scene { title: title.into(), pages, pics })
}

/// 칸 밖으로 나간 도형을 칸 끝에서 자름 (화면에서는 넘친 것이 가려지지만 다른 프로그램에는 다 보이므로)
pub fn trim(p: &mut Value) {
    let (pw, ph) = (f(&p["w"]), f(&p["h"])); let mut out = 0;
    let Some(items) = p["items"].as_array_mut() else { return };
    let mut o: Vec<Value> = Vec::with_capacity(items.len());
    for mut it in std::mem::take(items) {
        if pw > 0.0 && ph > 0.0 && gone(&it, pw, ph) { out += 1; continue; }
        let cl = it.as_object_mut().and_then(|m| m.remove("cl"));
        let cp = it.as_object_mut().and_then(|m| m.remove("cp"));
        let Some(c) = cl.filter(|c| arr(c).len() == 4) else { o.push(it); continue };
        let c = [f(&c[0]), f(&c[1]), f(&c[0]) + f(&c[2]), f(&c[1]) + f(&c[3])];
        let s = geom::map(&geom::parse(st(&it["d"])), &geom::mx(&it["m"])); let b = geom::bounds(&s);
        if b[0] >= c[0] - 0.6 && b[1] >= c[1] - 0.6 && b[2] <= c[2] + 0.6 && b[3] <= c[3] + 0.6 { if cp.is_none() { o.push(it); continue; } }
        if b[2] < c[0] || b[3] < c[1] || b[0] > c[2] || b[1] > c[3] { continue; }
        let cps: Vec<geom::Shape> = cp.iter().flat_map(arr).map(|l| arr(l).iter().flat_map(|q| geom::shape(&geom::map(&geom::parse(st(&q["d"])), &geom::mx(&q["m"])))).collect()).collect();
        it["m"] = json!([1, 0, 0, 1, 0, 0]);
        if it["f"].is_object() { let mut q = geom::cut_fill(&s, c); for l in &cps { q = geom::cut_fill_by(&q, l); } let d = geom::d_of(&q); if !d.is_empty() { let mut a = it.clone(); for k in ["s", "ms", "me"] { a.as_object_mut().map(|m| m.remove(k)); } a["d"] = json!(d); o.push(a); } }
        if it["s"].is_object() { let mut r = geom::cut_line(&s, c); for l in &cps { r = geom::cut_line_by(&r, l); } if r.len() > 1 { let (h, t) = (geom::ends(&s), geom::ends(&r)); it["d"] = json!(geom::d_of(&r)); let m = it.as_object_mut().unwrap(); m.remove("f"); if h.0 != t.0 { m.remove("ms"); } if h.1 != t.1 { m.remove("me"); } o.push(it); } }
    }
    *items = o;
    if out > 0 { p["out"] = json!(out); } // 알릴 때 씀
}
/// 돌린 상자를 두르는 네모 [왼쪽, 위, 오른쪽, 아래]
fn around(o: &Value, x: f64, y: f64, w: f64, h: f64) -> [f64; 4] {
    let (cx, cy, a, _) = geom::turned(o, x, y, w, h); let (s, c) = a.to_radians().sin_cos(); let (p, q) = ((w * c).abs() + (h * s).abs(), (w * s).abs() + (h * c).abs());
    [cx - p / 2.0, cy - q / 2.0, cx + p / 2.0, cy + q / 2.0]
}
/// 용지 밖에 완전히 나간 물건인지 (돌린 것은 돌린 자리로). 파일에 넣지 않음 — 다른 문서와 합칠 때 튀어나오지 않게
fn gone(o: &Value, w: f64, h: f64) -> bool {
    let b = if o["d"].is_string() { geom::bounds(&geom::path_of(o)) } else {
        if !["x", "y", "w", "h"].iter().all(|k| o[*k].is_number()) { return false; }
        let (mut x, y, mut bw, bh) = (f(&o["x"]), f(&o["y"]), f(&o["w"]), f(&o["h"])); if o["tx"].is_array() { let (a, e) = (f(&o["tx"][0]), x + bw); bw = e.max(a + f(&o["tx"][1])); x = x.min(a); bw -= x; } // 상자보다 넘친 글까지
        around(o, x, y, bw, bh)
    };
    let m = 1.0 + f(&o["s"]["w"]); b[2] < -m || b[3] < -m || b[0] > w + m || b[1] > h + m
}
/// 같은 칸에서 위아래로 이어진 글 상자를 하나로 (고치기 쉽게)
pub fn tidy(p: &mut Value) {
    let Some(items) = p["items"].as_array_mut() else { return };
    let mut o: Vec<Value> = vec![];
    for it in std::mem::take(items) {
        if let Some(l) = o.last_mut() {
            let gap = f(&it["y"]) - f(&l["y"]) - f(&l["h"]);
            let same = |k: &str| l[k] == it[k];
            if it["t"] == "t" && l["t"] == "t" && !st(&it["k"]).is_empty() && ["k", "op", "turn", "rot", "li"].iter().all(|k| same(k)) && (f(&l["x"]) - f(&it["x"])).abs() < 0.8 && (f(&l["w"]) - f(&it["w"])).abs() < 1.5 && gap > -1.5 && gap < f(&it["lh"]).max(f(&l["lh"])) * 1.2 {
                if !l["bl"].is_array() { let b = json!([{"n": arr(&l["ps"]).len(), "lh": l["lh"], "al": l["al"], "gap": 0}]); l["bl"] = b; }
                let mut add = if it["bl"].is_array() { arr(&it["bl"]).to_vec() } else { vec![json!({"n": arr(&it["ps"]).len(), "lh": it["lh"], "al": it["al"]})] };
                add[0]["gap"] = json!(gap.max(0.0));
                if let Some(b) = l["bl"].as_array_mut() { b.extend(add); }
                if let (Some(a), Some(b)) = (l["ps"].as_array_mut(), it["ps"].as_array()) { a.extend(b.iter().cloned()); }
                l["n"] = json!(f(&l["n"]) + f(&it["n"])); l["h"] = json!(f(&it["y"]) + f(&it["h"]) - f(&l["y"]));
                continue;
            }
        }
        o.push(it);
    }
    *items = o;
}
/// 글 상자의 문단들: (조각들, 줄 높이, 맞춤, 앞 간격)
pub fn paras(o: &Value) -> Vec<(&[Value], f64, &str, f64)> {
    let ps = arr(&o["ps"]);
    let mut r: Vec<_> = ps.iter().map(|p| (arr(p), f(&o["lh"]), st(&o["al"]), 0.0)).collect();
    let mut i = 0;
    for b in arr(&o["bl"]) { for j in 0..b["n"].as_u64().unwrap_or(0) as usize { if let Some(x) = r.get_mut(i + j) { x.1 = f(&b["lh"]); x.2 = st(&b["al"]); if j == 0 { x.3 = f(&b["gap"]); } } } i += b["n"].as_u64().unwrap_or(0) as usize; }
    r
}
pub fn big(rs: &[Value]) -> f64 { rs.iter().map(|r| f(&r["z"])).fold(0.0, f64::max) }

#[cfg(test)]
mod t {
    use super::*;
    /// 사진에 적힌 찍은 자리 · 주석은 떼고, 그림 · 방향은 그대로
    #[test] fn photo_notes_are_removed() {
        use image::ImageDecoder; let im = image::RgbImage::from_fn(40, 24, |x, y| image::Rgb([x as u8 * 5, y as u8 * 9, 80])); let mut j = vec![]; image::codecs::jpeg::JpegEncoder::new_with_quality(&mut j, 90).encode_image(&im).unwrap();
        let mut e = b"Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0GPSHERE".to_vec(); let mut d = j[..2].to_vec(); for k in [0xE1, 0xED, 0xFE] { d.extend([0xFF, k, 0, e.len() as u8 + 2]); d.extend(&e); e = b"GPSHERE".to_vec(); } d.extend(&j[2..]); d.extend(b"GPSHERE");
        let p = pic_bytes(d.clone()).unwrap(); assert!(!p.data.get().windows(7).any(|w| w == b"GPSHERE")); assert_eq!(image::load_from_memory(&p.data.get()).unwrap().to_rgb8(), image::load_from_memory(&d).unwrap().to_rgb8());
        assert_eq!(image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(&p.data.get()[..])).unwrap().orientation().unwrap().to_exif(), 6);
        assert_eq!(pic_bytes(p.data.get().to_vec()).unwrap().data.get(), p.data.get()); assert!(pic_bytes(j[..j.len() - 2].to_vec()).is_some());
        let mut g = std::io::Cursor::new(vec![]); im.write_to(&mut g, image::ImageFormat::Png).unwrap(); let g = g.into_inner(); let mut t = g[..33].to_vec(); t.extend([0, 0, 0, 7]); t.extend(b"tEXtGPSHERE\0\0\0\0"); t.extend(&g[33..]); assert_eq!(pic_bytes(t).unwrap().data.get(), g);
    }
    #[test] fn outside_items_are_dropped() {
        let far = json!({"a": 20, "cx": 1845, "cy": 325}); let near = json!({"a": 45, "cx": 1020, "cy": 125});
        let mut p = json!({"w": 1000, "h": 700, "items": [{"t": "t", "x": 1100, "y": 10, "w": 90, "h": 20}, {"t": "r", "x": 1800, "y": 300, "w": 90, "h": 50, "turn": far}, {"t": "r", "x": 1005, "y": 100, "w": 90, "h": 50, "turn": near}, {"t": "r", "x": 960, "y": 100, "w": 90, "h": 50}, {"t": "t", "x": -100, "y": 10, "w": 90, "h": 20, "tx": [0, 200]}, {"t": "p", "d": "M1100 10H1200V50Z", "f": {"c": "#000000"}}]});
        trim(&mut p); assert_eq!(p["out"], 3); assert_eq!(arr(&p["items"]).iter().map(|o| f(&o["x"])).collect::<Vec<_>>(), [1005.0, 960.0, -100.0]);
    }
}
