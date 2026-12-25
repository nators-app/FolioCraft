//! v2.6.26 다른 프로그램과 연결 — 파워포인트(pptx) · 인디자인(idml) · 일러스트레이터(svg)로 내보내고, 그 파일들과 PDF를 들여옴.
//! 가운데에 「물건 목록」 하나를 둠: 페이지마다 글 · 그림 · 네모 · 도형 · 표를 px(1/96인치)로 적은 것.
//!   내보내기 = 그려진 화면 → 물건 목록(walk.js) → 형식마다의 쓰기   /   들여오기 = 형식마다의 읽기 → 물건 목록 → 새 PAS 문서
//! 형식의 짜임은 공개 규격(ECMA-376 · IDML 규격서 · SVG 1.1)만 보고 새로 짬.
pub mod geom;
pub mod idml;
pub mod job;
pub mod pptx;
pub mod svg;
pub mod zipx;

use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

/// 그려진 페이지를 읽는 글 — 열려 있는 PAS 화면과 화면 없는 브라우저가 같이 씀
pub const WALK: &str = include_str!("walk.js");
pub struct Pic { pub ext: &'static str, pub data: Vec<u8>, pub w: u32, pub h: u32 }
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
/// 숫자를 짧게
pub fn n(v: f64) -> String { pas_core::shapes::num(v) }

/// 그림 자료(data 주소) → 파워포인트 · 인디자인이 아는 형식(png · jpg)
pub fn pic(url: &str) -> Option<Pic> {
    let (head, body) = url.split_once(',')?;
    let raw = if head.contains(";base64") { pas_core::b64::decode(body).ok()? } else { return None };
    pic_bytes(raw)
}
pub fn pic_bytes(raw: Vec<u8>) -> Option<Pic> {
    use image::ImageFormat as F;
    let k = image::guess_format(&raw).ok()?;
    let r = image::ImageReader::with_format(std::io::Cursor::new(&raw), k);
    let (w, h) = r.into_dimensions().ok()?;
    match k {
        F::Png => Some(Pic { ext: "png", data: raw, w, h }),
        F::Jpeg => Some(Pic { ext: "jpg", data: raw, w, h }),
        _ => { let im = image::load_from_memory_with_format(&raw, k).ok()?; let mut o = std::io::Cursor::new(vec![]); im.write_to(&mut o, F::Png).ok()?; Some(Pic { ext: "png", data: o.into_inner(), w, h }) }
    }
}

/// 시안 HTML을 화면 없는 브라우저로 그려 물건 목록으로. lines = 글을 줄마다 나눔(SVG)
pub fn scene(html: &Path, range: &str, title: &str, lines: bool, wait_ms: u64) -> Result<Scene, String> {
    use crate::{cdp, export};
    let (browser, _) = export::find_browser("auto").ok_or("Edge도 Chrome도 찾지 못했습니다")?;
    cdp::step("페이지를 그리는 중", 0, 0)?;
    let mut c = cdp::Cdp::launch(&browser)?;
    if !c.open(&format!("{}#print={}", export::file_url(html), export::frag(range)), Duration::from_millis(wait_ms.max(30_000)))? { return Err("페이지를 다 그리지 못했습니다".into()); }
    if lines { c.eval("window.__pasLines = true"); }
    let cnt = c.eval_wait(WALK)?.as_u64().unwrap_or(0) as usize;
    if cnt == 0 { return Err("내보낼 페이지가 없습니다".into()); }
    let mut pages = vec![];
    for i in 0..cnt {
        cdp::step(&format!("페이지 읽는 중 {}/{}", i + 1, cnt), i + 1, cnt)?;
        let v = c.eval_wait(&format!("window.__pasWalk({})", i)).map_err(|e| format!("{}페이지를 읽지 못했습니다: {}", i + 1, e))?;
        let mut v: Value = serde_json::from_str(st(&v)).map_err(|e| format!("{}페이지를 읽지 못했습니다: {}", i + 1, e))?;
        trim(&mut v);
        if !lines { tidy(&mut v); }
        pages.push(v);
    }
    let top = pages.iter().flat_map(|p| arr(&p["items"])).filter_map(|o| o["n"].as_u64().filter(|_| o["t"] == "i")).max().map(|m| m as usize + 1).unwrap_or(0);
    let mut pics = vec![];
    for i in 0..top {
        cdp::step(&format!("그림 담는 중 {}/{}", i + 1, top), i + 1, top)?;
        pics.push(c.eval_wait(&format!("window.__pasImg({})", i)).ok().and_then(|u| pic(st(&u))));
    }
    Ok(Scene { title: title.into(), pages, pics })
}

/// 칸 밖으로 나간 도형을 칸 끝에서 자름 (화면에서는 넘친 것이 가려지지만 다른 프로그램에는 다 보이므로)
pub fn trim(p: &mut Value) {
    let Some(items) = p["items"].as_array_mut() else { return };
    let mut o: Vec<Value> = Vec::with_capacity(items.len());
    for mut it in std::mem::take(items) {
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
