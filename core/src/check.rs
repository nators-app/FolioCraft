//! 검사기 — 판밖 · 겹침(z가 같은 칸끼리) · 빈칸 · 작은글자(5pt 아래) · 넘칠 수 있음(글자 수 어림)
//! v2.6.9: 머리겹침(밀리미터 자리 칸이 머리 띠를 덮음) · 이름표겹침(같은 이름표 둘)
//! 결과: `[{"종류":"넘침|겹침|판밖|작은글자|빈칸|머리겹침|이름표겹침","쪽":3,"칸":"3_2","말":"쉬운 한국어 한 줄"}]`
//! 쪽은 0부터(칸 이름 앞 숫자와 같음). 글 넘침은 화면(DOM)이 정확하고, 여기서는 「넘칠 수 있음」만 어림한다.
use crate::doc::PasDoc;
use crate::util::*;
use serde_json::{json, Value};

pub const MIN_PT: f64 = 5.0;
const PT_MM: f64 = 25.4 / 72.0;

fn item(kind: &str, p: usize, k: &str, said: String) -> Value { json!({"종류": kind, "쪽": p, "칸": k, "말": said}) }

/// 문서 전체 검사 (pages = None) 또는 몇 쪽만
pub fn check(doc: &PasDoc, pages: Option<&[usize]>) -> Vec<Value> {
    let mut out = vec![];
    let g = doc.grid();
    let all: Vec<usize> = (0..doc.page_count()).collect();
    let pe = doc.pan_eff();
    let (pw, ph, top, mt) = (fv(&pe["w"]), fv(&pe["h"]), fv(&pe["hdrTop"]), fv(&pe["mt"]));
    // 이름표 겹침 (문서 전체에서 하나뿐이어야 함)
    {
        let mut seen: std::collections::HashMap<String, String> = Default::default();
        for p in 0..doc.page_count() { for k in doc.page_keys(p) {
            let t = doc.tag(&k);
            if t.is_empty() { continue; }
            if let Some(o) = seen.get(&t) { if pages.map(|ps| ps.contains(&p)).unwrap_or(true) { out.push(json!({"종류": "이름표겹침", "쪽": p, "칸": k, "칸2": o, "말": format!("{}페이지 「{}」 칸의 이름표 「{}」를 다른 칸({})도 씁니다 — 명령이 헷갈리니 칸.이름표로 바꾸세요", p + 1, nm(doc, &k), t, o)})); } }
            else { seen.insert(t, k); }
        } }
    }
    for &p in pages.unwrap_or(&all) {
        let ks = doc.page_keys(p);
        let geos: Vec<(String, [i64; 4], i64)> = ks.iter().filter_map(|k| doc.geo(k).map(|gg| (k.clone(), gg, doc.sty(k)["z"].as_i64().unwrap_or(0)))).collect();
        let rects: Vec<[f64; 4]> = geos.iter().map(|(k, _, _)| doc.rect(k)).collect();
        let pg = &doc.plan()["쪽"][p];
        let has_head = pg["헤더"].as_bool() != Some(false) || doc.ed()["hd"][p.to_string()]["넣기"].as_bool() == Some(true);
        for (i, (k, a, _)) in geos.iter().enumerate() {
            let name = nm(doc, k);
            if let Some(m) = doc.mm(k) {
                if m[0] < -0.01 || m[1] < -0.01 || m[0] + m[2] > pw + 0.01 || m[1] + m[3] > ph + 0.01 {
                    out.push(item("판밖", p, k, format!("{}페이지 「{}」 칸이 종이 밖으로 나갔습니다 (mm 자리 {:?}, 종이 {}×{}mm)", p + 1, name, m, pw, ph)));
                }
                if has_head && m[1] < mt - 0.05 && m[1] + m[3] > top + 0.05 {
                    out.push(item("머리겹침", p, k, format!("{}페이지 「{}」 칸이 머리 띠를 덮습니다 (칸 위 {:.1}mm, 머리 띠 {:.1}~{:.1}mm)", p + 1, name, m[1], top, mt)));
                }
                let _ = i;
                continue;
            }
            if a[0] < 0 || a[2] < 0 || a[0] + a[1] > g.cols || a[2] + a[3] > g.rows {
                out.push(item("판밖", p, k, format!("{}페이지 「{}」 칸이 페이지 밖으로 나갔습니다 (자리 {:?}, 페이지는 {}×{}칸)", p + 1, name, a, g.cols, g.rows)));
            }
        }
        for i in 0..geos.len() { for j in i + 1..geos.len() {
            let ((ka, _, za), (kb, _, zb)) = (&geos[i], &geos[j]);
            if za != zb { continue; }
            let (a, b) = (rects[i], rects[j]);
            const E: f64 = 0.05;
            if a[0] + E < b[0] + b[2] && b[0] + E < a[0] + a[2] && a[1] + E < b[1] + b[3] && b[1] + E < a[1] + a[3] {
                out.push(json!({"종류": "겹침", "쪽": p, "칸": ka, "칸2": kb, "말": format!("{}페이지 「{}」와 「{}」 칸이 겹칩니다 (앞뒤 순서가 같음)", p + 1, nm(doc, ka), nm(doc, kb))}));
            }
        } }
        for (k, _a, _) in &geos {
            let kind = doc.kind(k);
            let text = doc.text(k);
            let blk = doc.block(k);
            let has_dat = doc.ed()["dat"].get(k).map(|d| d.is_object()).unwrap_or(false);
            let special = blk.map(|b| !b["특수"].is_null() && sv(&b["특수"]) != "").unwrap_or(false);
            let has_img = doc.img_of(k).is_some();
            let name = nm(doc, k);
            let empty = match kind.as_str() {
                "img" | "dwg" => !has_img && !has_dat && !special,
                _ => text.trim().is_empty() && !has_img && !has_dat && !special && kind != "role",
            };
            if empty {
                let why = blk.and_then(|b| b["준비"].as_str().map(|s| s.to_string())).filter(|s| !s.is_empty());
                out.push(item("빈칸", p, k, format!("{}페이지 「{}」 칸이 비어 있습니다{}", p + 1, name, why.map(|w| format!(" — {}", w)).unwrap_or_default())));
            }
            // 글자 크기
            let pt = doc.font_pt(k);
            if !text.trim().is_empty() || has_dat {
                if pt < MIN_PT { out.push(item("작은글자", p, k, format!("{}페이지 「{}」 글자가 {}pt라 인쇄하면 읽기 어렵습니다 ({}pt 이상 권장)", p + 1, name, pt, MIN_PT))); }
            }
            if let Some(parts) = doc.ed()["rt"][k].as_array() {
                if let Some(min) = parts.iter().filter_map(|x| x["pt"].as_f64()).fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.min(x)))) {
                    if min < MIN_PT && pt >= MIN_PT { out.push(item("작은글자", p, k, format!("{}페이지 「{}」 글 일부가 {}pt입니다 ({}pt 이상 권장)", p + 1, name, min, MIN_PT))); }
                }
            }
            // 넘칠 수 있음 (글 칸만, 그림 · 자료 칸 빼고)
            if !has_img && !has_dat && !special && !text.trim().is_empty() {
                let st = doc.sty_eff(k);
                let pd = st["pd"].as_f64().unwrap_or(1.4);
                let lh = st["lh"].as_f64().unwrap_or(138.0) / 100.0;
                let rc = doc.rect(k);
                let w = rc[2] - 2.0 * pd;
                let lab_h = if doc.label(k).is_empty() || st["lb"].as_str() == Some("숨김") { 0.0 } else { 3.0 };
                let h = rc[3] - 2.0 * pd - lab_h;
                let need = text_height(&doc.text(k), pt, lh, w);
                if w <= 0.0 || need > h * 1.1 {
                    out.push(item("넘침", p, k, format!("{}페이지 「{}」 글이 넘칠 수 있습니다 (어림 {:.0}mm 필요, 칸 {:.0}mm) — 화면에서 확인하세요", p + 1, name, need, h.max(0.0))));
                }
            }
            // v2.6.13 색 수 제한(공모전 등)이 있는 프리셋: 제한 밖 번호 · 직접 지정 색
            if let Some(pr) = doc.info()["색프리셋"]["목록"].get(crate::pal::idx_of(doc.info(), &crate::pal::page_bundle(doc.plan(), p))) {
                let lim = pr["제한"].as_u64().unwrap_or(0) as usize;
                if lim > 0 {
                    let mut bad = std::collections::BTreeSet::new();
                    crate::pal::used_slots(&doc.sty_eff(k), &doc.ed()["dat"][k], &mut bad);
                    let over: Vec<String> = bad.iter().filter(|n| **n > lim).map(|n| format!("{}번", n)).collect();
                    if !over.is_empty() { out.push(item("색제한", p, k, format!("{}페이지 「{}」 칸이 색 수 제한({}색) 밖의 {} 색을 씁니다 — 통합정보 8번 색상 프리셋", p + 1, name, lim, over.join(" · ")))); }
                }
            }
        }
    }
    // v2.6.27 목차에 적힌 번호가 실제와 다름 · 뺀 묶음이 남음
    let nums = crate::toc::numbers(doc, &crate::toc::order(doc));
    for r in crate::toc::rows(doc, &nums) {
        if nums.get(r.page).copied().flatten().is_none() && r.want.is_none() { continue; } // 목차 자체를 뺀 때
        if !pages.map(|ps| ps.contains(&r.page)).unwrap_or(true) { continue; }
        match r.want {
            None => out.push(item("목차뺌", r.page, &r.kan, format!("{}페이지 목차의 「{}」은(는) 지금 뺀 묶음입니다", r.page + 1, r.name))),
            Some(n) if n != r.old => out.push(item("목차", r.page, &r.kan, format!("{}페이지 목차의 「{}」은(는) {}페이지로 적혀 있지만 실제로는 {}페이지입니다 (목차.맞추기로 고침)", r.page + 1, r.name, r.old, n))),
            _ => {}
        }
    }
    out
}

/// 글 높이 어림 (mm): 한글 · 넓은 글자 1em, 영문 · 숫자 · 빈칸 0.55em
pub fn text_height(t: &str, pt: f64, lh: f64, w: f64) -> f64 {
    let em = pt * PT_MM;
    let w = w.max(em);
    let mut lines = 0.0;
    for para in t.split('\n') {
        let width: f64 = para.chars().map(|c| if (c as u32) < 0x2E80 { 0.55 } else { 1.0 }).sum::<f64>() * em;
        lines += (width / w).ceil().max(1.0);
    }
    lines * em * lh
}

fn nm(doc: &PasDoc, k: &str) -> String { let l = doc.label(k); if l.is_empty() { k.to_string() } else { l } }

/// 사람이 읽는 글로
pub fn to_text(items: &[Value]) -> String {
    if items.is_empty() { return "검사: 문제 없음".into(); }
    let mut s = format!("검사: {}건\n", items.len());
    for it in items { s += &format!("  · [{}] {}\n", sv(&it["종류"]), sv(&it["말"])); }
    s
}
