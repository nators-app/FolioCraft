//! v2.6.28 데이터 지도 — 어느 그림이 어느 페이지 칸에 쓰였나 · 안 쓴 자료 · 프로젝트별 · 낱말 찾기
//! 읽기만 함. 파일을 여는 일은 바깥(pas_tools mapfs)이 하고, 여기는 값만 받아 셈
use crate::util::{sv, Grid};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// 그림 파일 하나
#[derive(Clone, Default)]
pub struct Pic {
    /// 보여 줄 이름 (폴더 안 상대 길)
    pub file: String,
    /// 자료소스의 원본인가 (아니면 문서 폴더의 사본)
    pub origin: bool,
    pub w: u32,
    pub h: u32,
    pub md5: String,
    /// 16×16 밝기 차이 지문 · 8×8 색
    pub dh: [u64; 4],
    pub col: Vec<u8>,
    /// 거의 한 색이라 비슷한 그림 찾기에서 뺌
    pub flat: bool,
    /// 「01」 처럼 (모르면 빈 글)
    pub project: String,
}
/// 칸(또는 복합 칸 조각)에 놓인 그림 자리
#[derive(Clone, Debug)]
pub struct Slot {
    pub page: usize,
    pub tag: String,
    pub file: String,
    /// 문서 폴더에 있는 그림 (아니면 자료소스)
    pub added: bool,
    pub mm: [f64; 2],
    pub crop: [f64; 4],
    pub rot: i64,
    pub contain: bool,
}

/// 「P01」·「01」 → 「01」, 그 밖은 「공통」
pub fn project_of(section: &str) -> String {
    let d = section.trim().trim_start_matches(['P', 'p']);
    if !d.is_empty() && d.len() <= 3 && d.chars().all(|c| c.is_ascii_digit()) { d.to_string() } else { "공통".to_string() }
}
fn pages_of(plan: &Value) -> &[Value] { plan["쪽"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) }
pub fn pages(plan: &Value) -> Vec<Value> {
    pages_of(plan).iter().enumerate().map(|(i, p)| {
        let mut title = sv(&p["대제목"]);
        if title.is_empty() { title = sv(&p["머리"]["글"]); }
        json!({"no": i + 1, "name": sv(&p["이름"]), "title": title, "project": project_of(&sv(&p["구역"]))})
    }).collect()
}
fn rect(g: &Grid, b: &Value) -> [f64; 4] {
    if let Some(m) = crate::doc::mm_of(&b["mm"]) { return m; }
    let n = |k: &str| b[k].as_i64().unwrap_or(0);
    [g.x(n("c")), g.y(n("r")), g.ww(n("n").max(1)), g.hh(n("m").max(1))]
}
fn blocks(p: &Value) -> &[Value] { p["블록"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) }
fn parts(b: &Value) -> &[Value] { b["자료"]["칸"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) }
fn tag_of(b: &Value, i: usize) -> String { let t = sv(&b["이름표"]); if t.is_empty() { format!("{}번째 칸", i + 1) } else { t } }

/// 굳힌 배치표에서 그림 자리를 모두
pub fn slots(plan: &Value) -> Vec<Slot> {
    let g = Grid::new(&plan["판"]);
    let mut v = vec![];
    for (pi, p) in pages_of(plan).iter().enumerate() {
        for (bi, b) in blocks(p).iter().enumerate() {
            let [_, _, w, h] = rect(&g, b);
            let mut one = |sp: &Value, w: f64, h: f64| {
                let file = sv(&sp["파일"]);
                if file.is_empty() { return; }
                let c: Vec<f64> = sp["자르기"].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
                let crop = if let [a, b, c, d] = c[..] { [a, b, c, d] } else { [0.0, 0.0, 1.0, 1.0] };
                v.push(Slot { page: pi, tag: tag_of(b, bi), file, added: sp["추가"].as_bool() == Some(true), mm: [w, h], crop, rot: sp["돌리기"].as_i64().unwrap_or(0), contain: sv(&sp["맞춤"]) == "contain" });
            };
            one(&b["그림"], w, h);
            for pt in parts(b) {
                let f = |k: &str| pt[k].as_f64().filter(|x| *x > 0.0 && *x <= 1.0).unwrap_or(1.0);
                one(&pt["그림"], w * f("w"), h * f("h"));
            }
        }
    }
    v
}
/// 인쇄에서의 촘촘함 (dpi)
pub fn dpi(s: &Slot, w: u32, h: u32) -> f64 {
    let (mut pw, mut ph) = (w as f64 * (s.crop[2] - s.crop[0]).abs(), h as f64 * (s.crop[3] - s.crop[1]).abs());
    if matches!(s.rot.rem_euclid(360), 90 | 270) { std::mem::swap(&mut pw, &mut ph); }
    if s.mm[0] <= 0.0 || s.mm[1] <= 0.0 { return 0.0; }
    let (a, b) = (pw / (s.mm[0] / 25.4), ph / (s.mm[1] / 25.4));
    if s.contain { a.max(b) } else { a.min(b) }
}
/// 내용은 다르지만 눈으로 비슷한가 (모양 · 색 · 비율)
pub fn similar(a: &Pic, b: &Pic) -> bool {
    if a.flat || b.flat || a.md5 == b.md5 || a.h == 0 || b.h == 0 || a.col.len() != b.col.len() || a.col.is_empty() { return false; }
    let dist: u32 = a.dh.iter().zip(b.dh.iter()).map(|(x, y)| (x ^ y).count_ones()).sum();
    let ar = (a.w as f64 / a.h as f64) / (b.w as f64 / b.h as f64);
    let col = a.col.iter().zip(b.col.iter()).map(|(x, y)| (*x as i32 - *y as i32).unsigned_abs()).sum::<u32>() as f64 / a.col.len() as f64;
    dist <= 20 && (0.9..1.1).contains(&ar) && col <= 8.0
}

/// 지도 한 장. `found[i]` = 자리 i의 그림이 pics의 몇 번째인지
pub fn build(plan: &Value, slots: &[Slot], found: &[Option<usize>], pics: &[Pic]) -> Value {
    let pages = pages(plan);
    let proj = |p: usize| sv(&pages.get(p).map(|x| x["project"].clone()).unwrap_or_default());
    let at = |s: &Slot| json!({"page": s.page + 1, "tag": s.tag, "project": proj(s.page)});
    let (mut uses, mut missing, mut low) = (vec![], vec![], vec![]);
    // 내용(md5)마다 쓰인 자리
    let mut by: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, s) in slots.iter().enumerate() {
        let Some(p) = found.get(i).copied().flatten().and_then(|j| pics.get(j)) else { let mut o = at(s); o["file"] = json!(s.file); missing.push(o); continue };
        let d = dpi(s, p.w, p.h).round();
        let mut o = at(s);
        o["file"] = json!(p.file); o["dpi"] = json!(d); o["w"] = json!(p.w); o["h"] = json!(p.h);
        if d > 0.0 && d < 150.0 { low.push(o.clone()); }
        uses.push(o);
        by.entry(p.md5.as_str()).or_default().push(i);
    }
    let where_of = |md5: &str| -> Vec<Value> { by.get(md5).map(|l| l.iter().filter_map(|i| slots.get(*i)).map(at).collect()).unwrap_or_default() };
    let repeat: Vec<Value> = by.iter().filter(|(_, l)| l.len() > 1).map(|(md5, l)| {
        let files: BTreeSet<&str> = l.iter().filter_map(|i| found.get(*i).copied().flatten()).filter_map(|j| pics.get(j)).map(|p| p.file.as_str()).collect();
        json!({"files": files, "at": where_of(md5)})
    }).collect();
    // 안 쓴 자료: 쓰인 것과 내용이 같지 않은 파일 (원본은 비슷하게 줄여 넣은 것도 쓴 것으로 봄)
    let used: Vec<&Pic> = by.keys().filter_map(|m| pics.iter().find(|p| p.md5 == *m)).collect();
    let mut seen = BTreeSet::new();
    let mut unused = vec![];
    for p in pics {
        if by.contains_key(p.md5.as_str()) || !seen.insert((p.md5.as_str(), p.origin)) { continue; }
        if used.iter().any(|u| similar(u, p) && u.origin != p.origin) { continue; }
        unused.push(json!({"file": p.file, "origin": p.origin, "project": p.project}));
    }
    // 원본을 모름: 문서 폴더의 쓰인 그림인데 자료소스에 같은(비슷한) 것이 없음
    let origins: Vec<&Pic> = pics.iter().filter(|p| p.origin).collect();
    let unknown = used.iter().filter(|u| !u.origin && !origins.iter().any(|o| o.md5 == u.md5 || similar(u, o))).count();
    let mut near = vec![];
    let mut reps: BTreeMap<&str, &Pic> = BTreeMap::new();
    for p in pics { reps.entry(p.md5.as_str()).or_insert(p); }
    let reps: Vec<&Pic> = reps.into_values().collect();
    for (i, a) in reps.iter().enumerate() {
        for b in reps.iter().skip(i + 1) {
            if a.origin != b.origin || !similar(a, b) { continue; }
            near.push(json!({"a": a.file, "b": b.file, "a_px": [a.w, a.h], "b_px": [b.w, b.h], "a_at": where_of(&a.md5), "b_at": where_of(&b.md5)}));
        }
    }
    let mut ids: BTreeSet<String> = pages.iter().map(|p| sv(&p["project"])).collect();
    ids.extend(unused.iter().map(|u| sv(&u["project"])).filter(|x| !x.is_empty()));
    let projects: Vec<Value> = ids.iter().map(|id| json!({"id": id,
        "pages": pages.iter().filter(|p| sv(&p["project"]) == *id).map(|p| p["no"].clone()).collect::<Vec<_>>(),
        "used": uses.iter().filter(|u| sv(&u["project"]) == *id).count(),
        "unused": unused.iter().filter(|u| sv(&u["project"]) == *id).count()})).collect();
    json!({"pages": pages, "projects": projects, "uses": uses, "missing": missing, "unused": unused, "repeat": repeat, "similar": near, "low": low,
        "files": pics.len(), "origins": origins.len(), "unknown_origin": unknown})
}

// ───────────────────────── 낱말 찾기 ─────────────────────────
/// 찾아볼 글 한 덩이
#[derive(Clone, Debug)]
pub struct Unit {
    /// 어디 (칸 · 도장 · 기억)
    pub kind: &'static str,
    pub page: usize,
    pub tag: String,
    pub project: String,
    pub text: String,
}
fn svg_texts(svg: &str) -> String {
    svg.split("</text>").filter_map(|s| s.rfind("<text").and_then(|i| s.get(i..))).filter_map(|s| s.find('>').and_then(|i| s.get(i + 1..)))
        .map(|s| { let mut out = String::new(); let mut skip = false; for c in s.chars() { match c { '<' => skip = true, '>' => skip = false, c if !skip => out.push(c), _ => {} } } out })
        .collect::<Vec<_>>().join(" ")
}
/// 칸마다: 글 · 표 · 그림 속 글자 · 칸 이름 · 그림 파일 이름
pub fn cells(plan: &Value) -> Vec<Unit> {
    let mut v = vec![];
    for (pi, p) in pages_of(plan).iter().enumerate() {
        let project = project_of(&sv(&p["구역"]));
        let head = [sv(&p["이름"]), sv(&p["대제목"]), sv(&p["머리"]["글"])].join(" ");
        if !head.trim().is_empty() { v.push(Unit { kind: "페이지", page: pi + 1, tag: String::new(), project: project.clone(), text: head }); }
        for (bi, b) in blocks(p).iter().enumerate() {
            let mut t: Vec<String> = vec![sv(&b["text"]), sv(&b["label"])];
            for row in b["자료"]["표"].as_array().into_iter().flatten() { for c in row.as_array().into_iter().flatten() { t.push(sv(c)); } }
            for pt in parts(b) { t.push(sv(&pt["text"])); t.push(sv(&pt["그림"]["파일"])); }
            t.push(svg_texts(&sv(&b["자료"]["svg"])));
            t.push(sv(&b["그림"]["파일"]));
            let text = t.into_iter().filter(|x| !x.trim().is_empty()).collect::<Vec<_>>().join(" ");
            if !text.is_empty() { v.push(Unit { kind: "칸", page: pi + 1, tag: tag_of(b, bi), project: project.clone(), text }); }
        }
    }
    v
}
/// 띄어 쓴 낱말들. 한글 낱말 끝의 조사는 떼고도 맞춰 봄
pub fn terms(q: &str) -> Vec<String> {
    const TAIL: [&str; 24] = ["에서는", "으로는", "에서", "으로", "까지", "부터", "에게", "이나", "이란", "은", "는", "이", "가", "을", "를", "의", "에", "로", "와", "과", "도", "만", "랑", "나"];
    q.to_lowercase().split_whitespace().map(|w| {
        for t in TAIL { if let Some(s) = w.strip_suffix(t) { if s.chars().count() >= 2 { return s.to_string(); } } }
        w.to_string()
    }).filter(|w| !w.is_empty()).collect()
}
/// 맞는 것부터: 낱말이 모두 든 것, 하나도 없으면 하나라도 든 것
pub fn search<'a>(units: &'a [Unit], q: &str, limit: usize) -> Vec<&'a Unit> {
    let ts = terms(q);
    if ts.is_empty() { return vec![]; }
    let mut hits: Vec<(usize, usize, &Unit)> = units.iter().filter_map(|u| {
        let h = u.text.to_lowercase();
        let n = ts.iter().filter(|t| h.contains(t.as_str())).count();
        let times: usize = ts.iter().map(|t| h.matches(t.as_str()).count()).sum();
        (n > 0).then_some((n, times, u))
    }).collect();
    let all = hits.iter().any(|h| h.0 == ts.len());
    hits.retain(|h| !all || h.0 == ts.len());
    hits.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)).then(a.2.page.cmp(&b.2.page)));
    hits.into_iter().take(limit).map(|h| h.2).collect()
}
/// 찾은 낱말 둘레의 글
pub fn excerpt(text: &str, q: &str, n: usize) -> String {
    let low: Vec<char> = text.chars().flat_map(|c| c.to_lowercase().next()).collect();
    let at = terms(q).iter().filter_map(|t| { let t: Vec<char> = t.chars().collect(); (!t.is_empty()).then(|| low.windows(t.len()).position(|w| w == t.as_slice())).flatten() }).min().unwrap_or(0);
    let from = at.saturating_sub(n / 4);
    let mut s: String = text.chars().skip(from).take(n).collect::<String>().replace('\n', " ");
    if from > 0 { s.insert(0, '…'); }
    if text.chars().count() > from + n { s.push('…'); }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan() -> Value {
        json!({"판": {"w": 420, "h": 297, "ml": 20, "mr": 20, "mt": 45, "mb": 19, "gut": 4, "rgut": 4, "cols": 12, "rows": 24}, "쪽": [
            {"구역": "C", "이름": "표지", "블록": [{"k": "img", "이름표": "표지그림", "c": 0, "n": 12, "r": 0, "m": 24, "그림": {"파일": "추가그림/a.png", "추가": true}}]},
            {"구역": "P01", "이름": "구조", "블록": [{"k": "text", "text": "2층 트러스가 실험실을 받친다"}, {"k": "img", "mm": [0, 0, 100, 100], "자료": {"칸": [{"그림": {"파일": "b.png"}, "w": 0.5, "h": 1}]}}]}]})
    }
    fn pic(f: &str, md5: &str, origin: bool) -> Pic { Pic { file: f.into(), origin, w: 1000, h: 1000, md5: md5.into(), dh: [0; 4], col: vec![100; 192], flat: false, project: "01".into() } }
    #[test]
    fn map_uses_unused_and_projects() {
        let p = plan();
        let s = slots(&p);
        assert_eq!(s.len(), 2);
        assert_eq!(s[1].mm, [50.0, 100.0]);
        let pics = vec![pic("그림/a.png", "A", false), Pic { flat: true, ..pic("01/b.png", "B", true) }, Pic { flat: true, ..pic("01/c.png", "C", true) }];
        let m = build(&p, &s, &[Some(0), Some(1)], &pics);
        assert_eq!(m["uses"].as_array().map(|a| a.len()), Some(2));
        assert_eq!(m["unused"][0]["file"], "01/c.png");
        assert_eq!(m["unused"].as_array().map(|a| a.len()), Some(1));
        assert_eq!(m["projects"][0]["id"], "01");
        assert_eq!(m["projects"][0]["pages"], json!([2]));
        assert_eq!(m["unknown_origin"], 1);
    }
    #[test]
    fn korean_particles_and_search() {
        let u = cells(&plan());
        let h = search(&u, "트러스를 실험실", 9);
        assert_eq!(h.len(), 1);
        assert_eq!((h[0].page, h[0].project.as_str()), (2, "01"));
        assert!(excerpt(&h[0].text, "트러스", 8).contains("트러스"));
        assert_eq!(svg_texts(r#"<svg><text x="1">가<tspan>나</tspan></text></svg>"#), "가나");
    }
    #[test]
    fn similar_needs_colour_too() {
        let a = pic("a", "A", false);
        let mut b = pic("b", "B", false);
        assert!(similar(&a, &b));
        b.col = vec![160; 192];
        assert!(!similar(&a, &b));
    }
}
