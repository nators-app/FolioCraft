//! v2.6.20 출력 점검 — 같은 페이지의 화면 캡처와 PDF 그림을 칸마다 견줌.
//! 글자 가장자리의 아주 작은 차이(그리는 도구가 달라 늘 있음)는 넘기고, 그림이 가려지거나 글이 안 보이는 칸을 짚어 냄.
use image::RgbImage;
use serde_json::{json, Value};
use std::path::Path;

/// 인쇄 모드 화면에서 i번째 페이지만 보이게 하고 그 페이지의 칸 자리(px)를 돌려주는 글
pub fn only_js(i: usize) -> String {
    format!(r#"(()=>{{const l=window.__pasW||(window.__pasW=[...document.querySelectorAll('.pwrap:not(.prtoff)')].filter(w=>w.querySelector('.sheet[data-p]')));
l.forEach((w,j)=>w.classList.toggle('prtoff',j!=={i}));window.scrollTo(0,0);const w=l[{i}];if(!w)return '[]';const s=w.querySelector('.sheet'),o=s.getBoundingClientRect();
return JSON.stringify([...s.querySelectorAll('.blk[data-k],.hdA')].filter(e=>e.offsetWidth>3&&e.offsetHeight>3).map(e=>{{const r=e.getBoundingClientRect(),t=e.querySelector(':scope > .lab .lt');
return {{k:e.dataset.k||'',n:e.classList.contains('hdA')?'페이지 머리':((t&&t.textContent||'').trim().slice(0,24)||(e.classList.contains('hasimg')?'그림 칸':'글 칸')),x:r.left-o.left,y:r.top-o.top,w:r.width,h:r.height,img:e.classList.contains('hasimg')}}}}))}})()"#)
}

const B: u32 = 8;
/// 8×8 픽셀 덩이의 평균색 (가로 칸수, 세로 칸수, 색)
fn blocks(im: &RgbImage) -> (u32, u32, Vec<[f32; 3]>) {
    let (w, h) = (im.width().div_ceil(B), im.height().div_ceil(B));
    let mut v = vec![[0f32; 3]; (w * h) as usize];
    let mut c = vec![0f32; (w * h) as usize];
    for (x, y, p) in im.enumerate_pixels() {
        let i = ((y / B) * w + x / B) as usize;
        if let (Some(a), Some(n)) = (v.get_mut(i), c.get_mut(i)) { for k in 0..3 { a[k] += p[k] as f32; } *n += 1.0; }
    }
    for (a, n) in v.iter_mut().zip(&c) { for x in a.iter_mut() { *x /= n.max(1.0); } }
    (w, h, v)
}
/// 칸 안 덩이들의 (평균에서 벗어난 정도 = 무늬 · 글의 양)
fn ink(v: &[[f32; 3]]) -> f32 {
    let n = v.len().max(1) as f32;
    let mut m = [0f32; 3];
    for a in v { for k in 0..3 { m[k] += a[k] / n; } }
    (v.iter().map(|a| (0..3).map(|k| (a[k] - m[k]).powi(2)).sum::<f32>()).sum::<f32>() / n).sqrt()
}
fn far(a: &[f32; 3], b: &[f32; 3]) -> f32 { (0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f32::max) }

/// 칸마다 견줌 → 이상한 칸들
pub fn cells(screen: &RgbImage, pdf: &RgbImage, kans: &[Value]) -> Vec<(String, String, String)> {
    let ((w, h, a), (_, _, b)) = (blocks(screen), blocks(pdf));
    let mut out = vec![];
    for k in kans {
        let g = |n: &str| k[n].as_f64().unwrap_or(0.0);
        let (x0, y0) = ((g("x").max(0.0) / B as f64).ceil() as u32, (g("y").max(0.0) / B as f64).ceil() as u32);
        let (x1, y1) = ((((g("x") + g("w")).max(0.0) / B as f64) as u32).min(w), (((g("y") + g("h")).max(0.0) / B as f64) as u32).min(h));
        if x1 <= x0 || y1 <= y0 { continue; }
        let idx: Vec<usize> = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y * w + x) as usize)).filter(|i| *i < a.len() && *i < b.len()).collect();
        if idx.len() < 2 { continue; }
        let (sa, sb): (Vec<_>, Vec<_>) = (idx.iter().map(|i| a[*i]).collect(), idx.iter().map(|i| b[*i]).collect());
        let share = sa.iter().zip(&sb).filter(|(p, q)| far(p, q) > 40.0).count() as f64 / idx.len() as f64;
        let (ia, ib) = (ink(&sa), ink(&sb));
        let pic = k["img"].as_bool() == Some(true);
        let say = if ia > 8.0 && ib < ia * 0.3 && share > 0.03 { if pic { "PDF에서 그림이 안 보입니다" } else { "PDF에서 내용이 안 보입니다" } }
            else if share > 0.25 { if pic { "PDF에서 그림이 화면과 다릅니다" } else { "PDF에서 색이나 내용이 화면과 다릅니다" } }
            else { continue };
        out.push((k["k"].as_str().unwrap_or("").to_string(), k["n"].as_str().unwrap_or("").to_string(), say.to_string()));
    }
    out
}

type Shot = Result<(Vec<u8>, Vec<Value>), String>;
/// PDF 모든 페이지를 화면 캡처와 견줌 (몇 줄기로 나눠서) → (쪽비교, 확인필요)
pub fn compare(pdf: &Path, pages: &[usize], shots: &[Shot]) -> (Vec<Value>, Vec<Value>) {
    let one = |i: usize, s: &Shot| -> (Value, Vec<Value>) {
        let pno = pages.get(i).copied().unwrap_or(i + 1);
        let r = (|| -> Result<(f64, Vec<(String, String, String)>), String> {
            let (png, kans) = s.as_ref().map_err(|e| e.clone())?;
            let a = image::load_from_memory(&crate::pdfr::render_png(pdf, i + 1, 96.0)?).map_err(|e| e.to_string())?.to_rgb8();
            let b = image::load_from_memory(png).map_err(|e| e.to_string())?.to_rgb8();
            let a = if a.dimensions() != b.dimensions() { image::imageops::resize(&a, b.width(), b.height(), image::imageops::FilterType::Triangle) } else { a };
            let bad = a.pixels().zip(b.pixels()).filter(|(p, q)| (0..3).any(|k| (p[k] as i32 - q[k] as i32).abs() > 48)).count();
            Ok((bad as f64 / (a.width() as f64 * a.height() as f64).max(1.0), cells(&b, &a, kans)))
        })();
        match r {
            Ok((x, c)) => (json!({"쪽번호": pno, "PDF쪽": i + 1, "다른비율": (x * 10000.0).round() / 10000.0, "판정": if !c.is_empty() { "확인필요" } else if x < 0.02 { "같음" } else if x < 0.10 { "조금 다름" } else { "다름" }}),
                c.into_iter().map(|(k, n, m)| json!({"페이지": pno, "칸": k, "이름": n, "말": m})).collect()),
            Err(e) => (json!({"쪽번호": pno, "PDF쪽": i + 1, "판정": "비교 못 함", "이유": e}), vec![]),
        }
    };
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).clamp(1, 4);
    let ctl = crate::cdp::ctl();
    let mut all: Vec<(usize, (Value, Vec<Value>))> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..n).map(|t| { let (one, ctl) = (&one, &ctl); sc.spawn(move || shots.iter().enumerate().skip(t).step_by(n).take_while(|_| !ctl.as_ref().map(|c| c.stopped()).unwrap_or(false)).map(|(i, s)| (i, one(i, s))).collect::<Vec<_>>()) }).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    all.sort_by_key(|x| x.0);
    let (mut list, mut bad) = (vec![], vec![]);
    for (_, (l, b)) in all { list.push(l); bad.extend(b); }
    (list, bad)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;
    fn page() -> RgbImage { RgbImage::from_fn(400, 300, |x, y| if x < 200 && (x / 16 + y / 16) % 2 == 0 { Rgb([40, 90, 120]) } else { Rgb([250, 250, 250]) }) }
    #[test]
    fn white_box_over_picture_is_found() {
        let kans = vec![json!({"k": "0_1", "n": "평면", "x": 0, "y": 0, "w": 200, "h": 300, "img": true}), json!({"k": "0_2", "n": "글", "x": 208, "y": 0, "w": 190, "h": 300})];
        let a = page();
        assert!(cells(&a, &a, &kans).is_empty());
        // 아주 조금 밀린 것(글자 그리는 도구 차이)은 넘김
        let soft = RgbImage::from_fn(400, 300, |x, y| *a.get_pixel((x + 1).min(399), y));
        assert!(cells(&a, &soft, &kans).is_empty());
        let white = RgbImage::from_pixel(400, 300, Rgb([255, 255, 255]));
        let r = cells(&a, &white, &kans);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].0.as_str(), r[0].2.as_str()), ("0_1", "PDF에서 그림이 안 보입니다"));
    }
}
