//! 고치는 파일(pptx · idml · svg)에 넣을 그림을 보이는 만큼만 잘라 다시 담음 — 잘려서 안 보이던 부분이 남에게 넘어가지 않게
//! 그림은 하나씩 꺼내 풀고, 자른 것은 다시 임시 파일에 둠 (300장이어도 메모리에 쌓이지 않게)
//! 한 파일에서 같은 자리를 쓰는 칸들은 그림 하나를 같이 씀
use super::{arr, f, geom, st, Pic, Raw, Scene, Spool};
use geom::Mx;
use serde_json::{json, Value};
use std::collections::BTreeMap;

type Px = [u32; 4]; // 왼쪽 위 오른쪽 아래 (바로 세운 그림의 화소)
fn area(r: &Px) -> u64 { (r[2] - r[0]) as u64 * (r[3] - r[1]) as u64 }
fn holds(a: &Px, b: &Px) -> bool { a[0] <= b[0] && a[1] <= b[1] && a[2] >= b[2] && a[3] >= b[3] }

/// 그림 물건에서 용지 안에 보이는 자리 (돌리기 전 자리로). 안 보이면 None
fn seen(o: &Value, w: f64, h: f64) -> Option<[f64; 4]> {
    let mut r = [f(&o["x"]), f(&o["y"]), f(&o["x"]) + f(&o["w"]), f(&o["y"]) + f(&o["h"])];
    let c = arr(&o["clip"]); if c.len() == 4 { r = [r[0].max(f(&c[0])), r[1].max(f(&c[1])), r[2].min(f(&c[0]) + f(&c[2])), r[3].min(f(&c[1]) + f(&c[3]))]; }
    if r[2] - r[0] < 0.01 || r[3] - r[1] < 0.01 { return None; }
    let at = |x, y| { let t = geom::turned(o, x, y, 0.0, 0.0); (t.0, t.1) }; let (p, q, s) = (at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0));
    let m: Mx = [q.0 - p.0, q.1 - p.1, s.0 - p.0, s.1 - p.1, p.0, p.1]; let back = super::pdf::inv(&m)?;
    // 돌린 자리에서 용지로 자른 뒤 되돌려 잼
    let l = geom::cut_fill(&geom::map(&geom::parse(&format!("M{} {}H{}V{}H{}Z", r[0], r[1], r[2], r[3], r[0])), &m), [0.0, 0.0, w, h]); if l.len() < 3 { return None; }
    let b = geom::bounds(&geom::map(&l, &back)); let r = [r[0].max(b[0]), r[1].max(b[1]), r[2].min(b[2]), r[3].min(b[3])];
    (r[2] - r[0] > 0.01 && r[3] - r[1] > 0.01).then_some(r)
}
/// 자를 자리들 → 실제로 담을 자리들. 다른 자리에 드는 것은 같이 쓰고, 겹쳐서 넓은 네모를 빈틈없이 채우면 그 네모 하나로 (어느 쪽도 안 보이던 데를 담지 않음)
fn share(mut l: Vec<Px>) -> Vec<Px> {
    l.sort_by_key(|r| std::cmp::Reverse(area(r))); let mut o: Vec<Px> = vec![]; for r in l { if !o.iter().any(|a| holds(a, &r)) { o.push(r); } }
    if o.len() < 2 || o.len() > 60 { return o; }
    let all = o.iter().fold([u32::MAX, u32::MAX, 0, 0], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]); if o.iter().map(area).sum::<u64>() < area(&all) { return o; }
    let cuts = |i: usize| { let mut v: Vec<u32> = o.iter().flat_map(|r| [r[i], r[i + 2]]).collect(); v.sort(); v.dedup(); v }; let (xs, ys) = (cuts(0), cuts(1));
    if xs.windows(2).all(|x| ys.windows(2).all(|y| o.iter().any(|r| holds(r, &[x[0], y[0], x[1], y[1]])))) { vec![all] } else { o }
}
struct Open { im: image::DynamicImage, icc: Vec<u8> }
/// 그림을 풀어 바로 세움 (사진의 방향 값대로)
fn open(p: &Pic) -> Option<Open> {
    use image::{metadata::Orientation as T, DynamicImage, ImageDecoder};
    fn go(mut d: impl ImageDecoder, jpg: bool) -> Option<Open> { let icc = d.icc_profile().ok().flatten().unwrap_or_default(); let t = if jpg { d.orientation().unwrap_or(T::NoTransforms) } else { T::NoTransforms }; let mut im = DynamicImage::from_decoder(d).ok()?; im.apply_orientation(t); Some(Open { im, icc }) }
    let d = p.data.get(); let c = std::io::Cursor::new(&d[..]); if p.ext == "jpg" { go(image::codecs::jpeg::JpegDecoder::new(c).ok()?, true) } else { go(image::codecs::png::PngDecoder::new(c).ok()?, false) }
}
/// 바로 세운 크기
fn upright(p: &Pic) -> (u32, u32, bool) {
    use image::ImageDecoder; if p.ext != "jpg" { return (p.w, p.h, false); }
    let d = p.data.get(); let t = image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(&d[..])).ok().and_then(|mut d| d.orientation().ok()).map(|t| t.to_exif()).unwrap_or(1); if t >= 5 { (p.h, p.w, true) } else { (p.w, p.h, t > 1) }
}
fn cut(p: &Pic, s: &Open, r: Px) -> Option<Pic> {
    use image::{codecs::{jpeg::JpegEncoder, png::PngEncoder}, DynamicImage, ImageEncoder};
    let mut im = s.im.crop_imm(r[0], r[1], r[2] - r[0], r[3] - r[1]); let (w, h) = (im.width(), im.height()); let mut o = vec![];
    // 색 프로파일은 그 색 갈래일 때만
    let icc = |im: &DynamicImage| if s.icc.get(16..20) == Some(if im.color().has_color() { &b"RGB "[..] } else { b"GRAY" }) { s.icc.clone() } else { vec![] };
    if p.ext == "jpg" {
        // 원본보다 커지지 않는 데까지만 화질을 낮춤
        for q in [93, 88, 82] { o.clear(); let mut e = JpegEncoder::new_with_quality(&mut o, q); let _ = e.set_icc_profile(icc(&im)); e.write_image(im.as_bytes(), w, h, im.color().into()).ok()?; if o.len() <= p.data.len() { break; } }
    } else {
        if s.icc.is_empty() && im.color().has_color() && im.to_rgba8().pixels().all(|p| p.0[0] == p.0[1] && p.0[1] == p.0[2]) { im = if im.color().has_alpha() { DynamicImage::ImageLumaA8(im.to_luma_alpha8()) } else { DynamicImage::ImageLuma8(im.to_luma8()) }; }
        let mut e = PngEncoder::new(&mut o); let _ = e.set_icc_profile(icc(&im)); e.write_image(im.as_bytes(), w, h, im.color().into()).ok()?;
    }
    Some(Pic { ext: p.ext, data: Raw::Mem(o), w, h })
}
/// 장면의 그림을 보이는 만큼으로 바꿈. apart = 페이지마다 파일이 따로(svg)라 다른 페이지에서 보이는 것도 담지 않음. 돌려줌: 자르지 못해 원본이 그대로 든 그림 수
pub fn crop(s: &mut Scene, apart: bool) -> Result<usize, String> {
    let ok = |l: &[Option<Pic>], n: usize| matches!(l.get(n), Some(Some(_)));
    let size: Vec<(u32, u32, bool)> = s.pics.iter().map(|p| p.as_ref().map(upright).unwrap_or((0, 0, false))).collect();
    let mut want: BTreeMap<(usize, usize), Vec<(usize, usize, Px)>> = BTreeMap::new(); // (그림, 파일) → (페이지, 물건, 자리)
    for (i, p) in s.pages.iter_mut().enumerate() {
        let (w, h) = (f(&p["w"]), f(&p["h"])); let mut out = 0; let Some(l) = p["items"].as_array_mut() else { continue };
        l.retain_mut(|o| { if o["t"] != "i" { return true; } let Some(r) = seen(o, w, h) else { out += 1; return false }; o["clip"] = json!([r[0], r[1], r[2] - r[0], r[3] - r[1]]); true });
        for (j, o) in l.iter().enumerate().filter(|(_, o)| o["t"] == "i") {
            let n = o["n"].as_u64().unwrap_or(0) as usize; if !ok(&s.pics, n) { continue; } let (pw, ph, _) = size[n]; let c = &o["clip"];
            let at = |v: f64, a: &str, b: &str, k: u32| (v - f(&o[a])) / f(&o[b]) * k as f64; let (x0, y0) = (at(f(&c[0]), "x", "w", pw), at(f(&c[1]), "y", "h", ph)); let (x1, y1) = (at(f(&c[0]) + f(&c[2]), "x", "w", pw), at(f(&c[1]) + f(&c[3]), "y", "h", ph));
            let mut r = [(x0 - 0.01).floor().max(0.0) as u32, (y0 - 0.01).floor().max(0.0) as u32, ((x1 + 0.01).ceil() as u32).min(pw), ((y1 + 0.01).ceil() as u32).min(ph)];
            let slim = |a: u32, k: u32| a as f64 <= k as f64 * 0.01; if slim(r[0].max(pw - r[2]), pw) && slim(r[1].max(ph - r[3]), ph) { r = [0, 0, pw, ph]; } // 거의 다 보이면 원본 그대로
            if r[2] > r[0] && r[3] > r[1] { want.entry((n, if apart { i } else { 0 })).or_default().push((i, j, r)); }
        }
        if out > 0 { p["out"] = json!(p["out"].as_u64().unwrap_or(0) + out); }
    }
    let mut old = std::mem::take(&mut s.pics); let mut new: Vec<Option<Pic>> = vec![]; let mut bad = 0; let total = want.len(); let at = Spool::new();
    let lost = |s: &mut Scene, new: &mut Vec<Option<Pic>>| { new.push(None); for p in &mut s.pages { for o in p["items"].as_array_mut().into_iter().flatten().filter(|o| o["t"] == "i" && o["new"].is_null()) { o["n"] = json!(new.len() - 1); } } };
    let mut now: (usize, Option<Open>) = (usize::MAX, None); let mut whole: BTreeMap<usize, usize> = BTreeMap::new(); let last: BTreeMap<usize, usize> = want.keys().copied().collect();
    for (k, ((n, file), l)) in want.iter().enumerate() {
        crate::cdp::step(&format!("그림 자르는 중 {}/{}", k + 1, total), k + 1, total)?;
        let (w, h, turned) = size[*n]; let full = [0, 0, w, h];
        for r in share(l.iter().map(|x| x.2).collect()) {
            // 다 보이는 그림은 원본 그대로 한 번만. 방향 값이 든 사진은 세워서 (다른 프로그램은 방향 값을 읽지 않음)
            let made = if r == full && !turned { None } else { if now.0 != *n { now = (*n, old[*n].as_ref().and_then(open)); } match (&old[*n], &now.1) { (Some(p), Some(q)) if (q.im.width(), q.im.height()) == (w, h) => cut(p, q, r), _ => None } };
            let (no, r) = match made { Some(p) => { new.push(Some(p.put_away(&at))); (new.len() - 1, r) } None => { let no = *whole.entry(*n).or_insert_with(|| { new.push(None); if r != full || turned { bad += 1; } new.len() - 1 }); (no, full) } };
            for (i, j, _) in l.iter().filter(|x| holds(&r, &x.2)) {
                let o = &mut s.pages[*i]["items"][*j]; if !o["new"].is_null() { continue; }
                let (x, y, ow, oh) = (f(&o["x"]), f(&o["y"]), f(&o["w"]), f(&o["h"])); let (kx, ky) = (ow / w as f64, oh / h as f64);
                o["x"] = json!(x + r[0] as f64 * kx); o["y"] = json!(y + r[1] as f64 * ky); o["w"] = json!((r[2] - r[0]) as f64 * kx); o["h"] = json!((r[3] - r[1]) as f64 * ky); o["n"] = json!(no); o["new"] = json!(1);
            }
        }
        if last.get(n) == Some(file) { if let Some(i) = whole.get(n) { new[*i] = old[*n].take(); } else { old[*n] = None; } }
    }
    if s.pages.iter().flat_map(|p| arr(&p["items"])).any(|o| o["t"] == "i" && o["new"].is_null()) { lost(s, &mut new); } // 읽지 못한 그림
    for p in &mut s.pages { for o in p["items"].as_array_mut().into_iter().flatten() { if let Some(m) = o.as_object_mut() { m.remove("new"); } } }
    s.pics = new; Ok(bad)
}
/// 칸이나 용지 끝에서 잘려 안 보이는 데가 있는 글 칸 수
pub fn hidden_text(s: &Scene) -> usize {
    s.pages.iter().map(|p| { let (w, h) = (f(&p["w"]), f(&p["h"])); let mut l: Vec<String> = arr(&p["items"]).iter().enumerate().filter(|(_, o)| o["t"] == "t" || o["t"] == "tb").filter(|(_, o)| o["hid"] == 1 || { let (x, bw) = if o["tx"].is_array() { (f(&o["tx"][0]), f(&o["tx"][1])) } else { (f(&o["x"]), f(&o["w"])) }; let b = super::around(o, x, f(&o["y"]), bw, f(&o["h"])); b[0] < -2.0 || b[1] < -2.0 || b[2] > w + 2.0 || b[3] > h + 2.0 }).map(|(i, o)| match st(&o["k"]) { "" => format!("#{}", i), k => k.into() }).collect(); l.sort(); l.dedup(); l.len() }).sum()
}

#[cfg(test)]
mod t {
    use super::*;
    /// 왼쪽 반은 파랑, 오른쪽 반은 자홍(안 보일 데)
    fn pic(ext: &'static str, w: u32, h: u32) -> Pic { let im = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| image::Rgb(if x < w / 2 { [(y % 40) as u8, 60, 200] } else { [255, 0, 255] }))); let mut o = std::io::Cursor::new(vec![]); im.write_to(&mut o, if ext == "png" { image::ImageFormat::Png } else { image::ImageFormat::Jpeg }).unwrap(); super::super::pic_bytes(o.into_inner()).unwrap() }
    fn pink(p: &Pic) -> usize { image::load_from_memory(&p.data.get()).unwrap().to_rgb8().pixels().filter(|p| p.0[0] > 200 && p.0[1] < 80 && p.0[2] > 200).count() }
    fn scene(items: Vec<Vec<Value>>, pics: Vec<Option<Pic>>) -> Scene { Scene { title: "시험".into(), pages: items.into_iter().map(|i| json!({"w": 1000, "h": 700, "items": i})).collect(), pics } }
    fn im(n: usize, x: f64, y: f64, w: f64, h: f64, c: [f64; 4]) -> Value { json!({"t": "i", "n": n, "x": x, "y": y, "w": w, "h": h, "clip": c}) }
    /// 자리는 그대로인데 안 보이는 데는 없음: 칸에서 잘림 · 용지에 걸침 · 비스듬히 돌림
    #[test] fn unseen_part_is_gone() {
        for ext in ["png", "jpg"] {
            let mut t = im(0, 300.0, 300.0, 400.0, 200.0, [300.0, 300.0, 196.0, 200.0]); t["turn"] = json!({"a": 30, "cx": 400, "cy": 400});
            let mut s = scene(vec![vec![im(0, 100.0, 50.0, 400.0, 200.0, [110.0, 60.0, 180.0, 100.0]), im(0, 804.0, 400.0, 400.0, 200.0, [804.0, 400.0, 400.0, 200.0]), t, im(0, 2000.0, 0.0, 400.0, 200.0, [2000.0, 0.0, 400.0, 200.0])]], vec![Some(pic(ext, 400, 200))]);
            assert_eq!(crop(&mut s, false).unwrap(), 0); assert_eq!(s.pages[0]["out"], 1); let l = arr(&s.pages[0]["items"]); assert_eq!(l.len(), 3);
            assert!(s.pics.iter().flatten().all(|p| pink(p) == 0), "{}", ext); assert!(s.pics.iter().flatten().all(|p| matches!(p.data, Raw::Disk(..))), "자른 것은 메모리에 두지 않음"); assert_eq!(l[0]["clip"], json!([110.0, 60.0, 180.0, 100.0])); assert!((f(&l[1]["clip"][2]) - 196.0).abs() < 0.01);
            for o in l { let p = s.pics[o["n"].as_u64().unwrap() as usize].as_ref().unwrap(); assert!((f(&o["w"]) - p.w as f64).abs() < 0.01 && (f(&o["h"]) - p.h as f64).abs() < 0.01); }
        }
    }
    /// 비스듬히 용지 밖으로 나간 그림은 남는 데만
    #[test] fn turned_over_the_edge() { let mut o = im(0, 900.0, 300.0, 400.0, 200.0, [900.0, 300.0, 400.0, 200.0]); o["turn"] = json!({"a": 90, "cx": 1100, "cy": 400}); let r = seen(&o, 1000.0, 700.0); assert!(r.is_none(), "{:?}", r); o["turn"] = json!({"a": 90, "cx": 1000, "cy": 400}); let r = seen(&o, 1000.0, 700.0).unwrap(); assert!((r[0] - 900.0).abs() < 0.01 && (r[2] - 1300.0).abs() < 0.01, "{:?}", r); }
    /// 같은 그림: 큰 자리에 드는 것은 같이 쓰고, 다 보이는 곳이 있으면 원본 하나. svg는 페이지마다 따로
    #[test] fn same_picture_is_shared() {
        let part = || im(0, 0.0, 0.0, 400.0, 200.0, [0.0, 0.0, 190.0, 200.0]); let small = || im(0, 0.0, 300.0, 400.0, 200.0, [20.0, 320.0, 100.0, 100.0]); let whole = || im(0, 500.0, 0.0, 400.0, 200.0, [500.0, 0.0, 400.0, 200.0]);
        let make = |apart| { let mut s = scene(vec![vec![part(), small(), part()], vec![whole(), whole()]], vec![Some(pic("jpg", 400, 200))]); crop(&mut s, apart).unwrap(); s };
        let s = make(false); assert_eq!(s.pics.len(), 1); assert_eq!(s.pics[0].as_ref().unwrap().data.get(), pic("jpg", 400, 200).data.get());
        let s = make(true); assert_eq!(s.pics.len(), 2); assert!(arr(&s.pages[0]["items"]).iter().all(|o| pink(s.pics[o["n"].as_u64().unwrap() as usize].as_ref().unwrap()) == 0));
        assert_eq!(share(vec![[0, 0, 60, 100], [40, 0, 100, 100]]), [[0, 0, 100, 100]]); assert_eq!(share(vec![[0, 0, 60, 100], [0, 0, 100, 60]]).len(), 2); assert_eq!(share(vec![[0, 0, 9, 9], [1, 1, 5, 5]]), [[0, 0, 9, 9]]);
    }
    /// 눕혀 찍은 사진은 세워 담고, 못 읽은 그림은 빈자리로 남음
    #[test] fn turned_photo_stands_up() {
        let j = pic("jpg", 60, 40).data.get().to_vec(); let mut d = j[..2].to_vec(); d.extend(b"\xFF\xE1\x00\x22Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0"); d.extend(&j[2..]);
        let mut s = scene(vec![vec![im(1, 0.0, 0.0, 40.0, 60.0, [0.0, 0.0, 40.0, 60.0]), im(0, 0.0, 0.0, 9.0, 9.0, [0.0, 0.0, 9.0, 9.0])]], vec![None, super::super::pic_bytes(d)]);
        assert_eq!(crop(&mut s, false).unwrap(), 0); let l = arr(&s.pages[0]["items"]); let p = s.pics[l[0]["n"].as_u64().unwrap() as usize].as_ref().unwrap(); assert_eq!((p.w, p.h), (40, 60)); assert!(!p.data.get().windows(4).any(|w| w == b"Exif")); assert!(s.pics[l[1]["n"].as_u64().unwrap() as usize].is_none());
    }
}
