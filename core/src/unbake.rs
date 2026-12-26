//! v2.6.20 저장한 문서를 다시 펼칠 때 — 「배치표」에 굳혀 둔 자르기를 「편집.view」(보이는 범위)와 원본 그림으로 되돌림
//! 문서를 읽을 때(doc::load_value) 한 번만 함. v2.6.30: 줄인 그림 · 칸 밖으로 옮긴 그림도 원본 자르기 · 맞춤 · 위치까지 되돌림
use crate::util::fv;
use serde_json::{json, Map, Value};

/// 옛 편집의 칸 이름 → 굳힌 배치표의 (쪽, 칸 번호). 굳힌 순서 = 남은 배치표 칸 다음에 새 칸
fn place(ed: &Value, plan: &Value, k: &str) -> Option<(usize, usize)> {
    let dead = |k: &str| ed["del"][k].as_bool().unwrap_or(false);
    if dead(k) { return None; }
    if let Some(a) = ed["add"].get(k) {
        let p = a["p"].as_u64()? as usize;
        let mine: Vec<&String> = ed["add"].as_object()?.iter().filter(|(x, a)| a["p"].as_u64() == Some(p as u64) && !dead(x)).map(|x| x.0).collect();
        let n = plan["쪽"].get(p)?.get("블록")?.as_array()?.len();
        return Some((p, n.checked_sub(mine.len())? + mine.iter().position(|x| *x == k)?));
    }
    let (p, i) = k.split_once('_')?;
    let (p, i): (usize, usize) = (p.parse().ok()?, i.parse().ok()?);
    Some((p, i.checked_sub((0..i).filter(|j| dead(&format!("{}_{}", p, j))).count())?))
}

const FULL: [f64; 4] = [0.0, 0.0, 1.0, 1.0];
/// 굳히면서 바뀌는 그림 지정 값
const KEEP: [&str; 4] = ["자르기", "맞춤", "위치", "돌리기"];
/// 저장할 때 보이는 범위 곁에 적어 두는 굳히기 전 값
pub fn origin(spec: &Value) -> Value { Value::Object(KEEP.iter().filter_map(|k| spec.get(*k).filter(|v| !v.is_null()).map(|v| (k.to_string(), v.clone()))).collect()) }

/// 배치표의 「보기」를 떼어 편집.view 꼴로 (칸 이름 → 보이는 범위)
pub fn take_views(plan: &mut Value) -> Map<String, Value> {
    let mut m = Map::new();
    for (p, pg) in plan["쪽"].as_array_mut().into_iter().flatten().enumerate() {
        for (i, b) in pg["블록"].as_array_mut().into_iter().flatten().enumerate() {
            let Some(v) = b.as_object_mut().and_then(|o| o.shift_remove("보기")) else { continue };
            let k = format!("{}_{}", p, i);
            m.insert(k.clone(), view(&k, fv(&v["z"]), fv(&v["ox"]), fv(&v["oy"]), v["r"].as_i64().unwrap_or(0)));
        }
    }
    m
}
fn view(k: &str, z: f64, ox: f64, oy: f64, r: i64) -> Value { let mut v = json!({"src": k, "z": z, "ox": ox, "oy": oy}); if r != 0 { v["r"] = json!(r); } v }

/// 저장된 보이는 범위와 칸 크기(mm)
struct Look { bw: f64, bh: f64, z: f64, ox: f64, oy: f64 }
/// 칸에 비친 그림 안 범위 (0~1로 자르기 전) [u0, v0, u1, v1]. ar = 원본(자르기까지)의 비율, ins = 「다 보이기」의 안쪽 여백
fn window(l: &Look, ar: f64, contain: bool, ins: f64) -> [f64; 4] {
    let w0 = if contain { (l.bw - ins).max(1.0).min((l.bh - ins).max(1.0) * ar) } else { l.bw.max(l.bh * ar) };
    let (du, dv) = (l.bw / 2.0 / (w0 * l.z), l.bh / 2.0 / (w0 * l.z / ar));
    [l.ox - du, l.oy - dv, l.ox + du, l.oy + dv]
}
fn clip(w: &[f64; 4]) -> [f64; 4] { [w[0].max(0.0), w[1].max(0.0), w[2].min(1.0), w[3].min(1.0)] }
/// 원본 자르기 o가 맞다면 굳힌 값이 저장본의 자르기 c · 위치 at(%)와 얼마나 어긋나는가 (0 = 똑같음). contained = 저장본이 「칸을 다 덮지 않음」
fn off(l: &Look, o: &[f64; 4], fr: f64, fit: (bool, f64), c: &[f64; 4], contained: bool, at: Option<(f64, f64)>) -> f64 {
    let (cw, ch) = (o[2] - o[0], o[3] - o[1]);
    if cw <= 0.0 || ch <= 0.0 { return 9.0; }
    let w = window(l, cw * fr / ch, fit.0, fit.1);
    let t = clip(&w);
    let got = [o[0] + t[0] * cw, o[1] + t[1] * ch, o[0] + t[2] * cw, o[1] + t[3] * ch];
    let mut e = got.iter().zip(c).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    if (w[0] >= -1e-3 && w[1] >= -1e-3 && w[2] <= 1.001 && w[3] <= 1.001) == contained { e += 0.05; }
    if let Some(at) = at.filter(|_| contained) {
        let pos = |a: f64, b: f64, ta: f64, tb: f64, len: f64| { let gap = (b - a) - (tb - ta); if gap / (b - a) * len > 0.5 { ((ta - a) / gap * 100.0).clamp(0.0, 100.0) } else { 50.0 } };
        for (got, was) in [(pos(w[0], w[2], t[0], t[2], l.bw), at.0), (pos(w[1], w[3], t[1], t[3], l.bh), at.1)] { e += ((got - was).abs() - 0.6).max(0.0) / 100.0; }
    }
    e
}
/// 굳힌 값과 보이는 범위에서 원본 자르기를 되짚음: 비율이 앞뒤가 맞는 곳을 찾음
fn solve(l: &Look, fr: f64, fit: (bool, f64), c: &[f64; 4]) -> Vec<[f64; 4]> {
    let at = |ar: f64| -> Option<([f64; 4], f64)> {
        let t = clip(&window(l, ar, fit.0, fit.1));
        if t[2] - t[0] < 1e-3 || t[3] - t[1] < 1e-3 { return None; }
        let (cw, ch) = ((c[2] - c[0]) / (t[2] - t[0]), (c[3] - c[1]) / (t[3] - t[1]));
        let (x, y) = (c[0] - t[0] * cw, c[1] - t[1] * ch);
        Some(([x, y, x + cw, y + ch], (cw * fr / ch / ar).ln()))
    };
    let step = |i: i32| (i as f64 * 0.01).exp();
    let mut out = vec![];
    for i in -300..300 {
        let (Some(a), Some(b)) = (at(step(i)), at(step(i + 1))) else { continue };
        if a.1 * b.1 > 0.0 { continue; }
        let (mut lo, mut hi) = (step(i), step(i + 1));
        for _ in 0..40 { let m = (lo + hi) / 2.0; match at(m) { Some(x) if x.1 * a.1 > 0.0 => lo = m, _ => hi = m } }
        let Some((o, _)) = at((lo + hi) / 2.0) else { continue };
        if o.iter().all(|x| (-0.004..=1.004).contains(x)) { out.push(o.map(|x| { let x = (x * 1e4).round() / 1e4; if x < 0.0005 { 0.0 } else if x > 0.9995 { 1.0 } else { x } })); }
    }
    out
}
/// 「원본」을 적지 않던 저장본: 원본 자르기(돌린 뒤 좌표)와 「다 보이기」인지. None = 되짚을 수 없음(굳힌 그대로가 화면과 같음)
fn guess(l: &Look, c: &[f64; 4], contained: bool, at: Option<(f64, f64)>, own: Option<bool>, fr: Option<f64>) -> Option<([f64; 4], bool)> {
    let fits: Vec<(bool, f64)> = match own { Some(true) => vec![(true, 1.0)], Some(false) => vec![(false, 0.0)], None => vec![(false, 0.0), (true, 0.0)] };
    if let Some(fr) = fr {
        let mut l1: Vec<([f64; 4], bool, f64)> = vec![];
        // 원본 전체 → 굳힌 자르기가 곧 원본 자르기 → (칸 밖으로 잘렸으면) 역산. 역산할 길이 있으면 둘째는 더 꼼꼼히 견줌
        for (o, near) in [(FULL, 0.004), (*c, if contained { 0.0005 } else { 0.004 })] { for f in &fits { l1.push((o, f.0, off(l, &o, fr, *f, c, contained, at))); } if let Some(x) = best(&l1).filter(|x| x.2 < near) { return Some((x.0, x.1)); } }
        if contained {
            for f in &fits { for o in solve(l, fr, *f, c) { l1.push((o, f.0, off(l, &o, fr, *f, c, contained, at))); } }
            return best(&l1).map(|x| (x.0, x.1));
        }
    }
    if matches(c, l.z, l.ox, l.oy, own == Some(true)) { return Some((FULL, own == Some(true))); }
    if contained { Some((*c, own.unwrap_or(l.z > 0.999))) } else { None }
}
/// 가장 덜 어긋난 것 (반올림만큼 비슷하면 앞의 것: 원본 전체 · 채우기가 먼저)
fn best(l: &[([f64; 4], bool, f64)]) -> Option<([f64; 4], bool, f64)> { let mut b: Option<([f64; 4], bool, f64)> = None; for x in l { if b.map(|b| x.2 < b.2 - 3e-4).unwrap_or(true) { b = Some(*x); } } b }

/// 굳힌 자르기가 「원본 전체 + 이 보이는 범위」에서 나온 값이 맞는가 (그림 비율을 모를 때)
fn matches(c: &[f64; 4], z: f64, ox: f64, oy: f64, contain: bool) -> bool {
    let (du, dv) = (c[2] - c[0], c[3] - c[1]);
    if du > 0.999 && dv > 0.999 { return true; }
    if z < 0.999 { return false; }
    let tight = if contain { du.min(dv) } else { du.max(dv) };
    let mid = |len: f64, a: f64, b: f64, o: f64| len > 0.999 || ((a + b) / 2.0 - o).abs() < 0.003;
    (tight - 1.0 / z).abs() < 0.003 && mid(du, c[0], c[2], ox) && mid(dv, c[1], c[3], oy)
}

/// 굳힌 그림 지정을 원본으로 되돌리고, 굳힌 배치표의 칸 이름으로 된 보이는 범위를 돌려줌.
/// ratio = 그림 지정 → 비율 (모르면 None)
pub fn restore_views(ed: &Value, plan: &mut Value, ratio: &dyn Fn(&Value) -> Option<f64>) -> Map<String, Value> {
    let mut out = Map::new();
    let grid = crate::util::Grid::new(&plan["판"]);
    for (k, v) in ed["view"].as_object().into_iter().flatten() {
        if ed["img"][k].as_str() != v["src"].as_str() { continue; }
        let Some((p, i)) = place(ed, plan, k) else { continue };
        let Some(b) = plan["쪽"].get_mut(p).and_then(|pg| pg.get_mut("블록")).and_then(|b| b.get_mut(i)) else { continue };
        let (z, ox, oy, r) = (fv(&v["z"]), fv(&v["ox"]), fv(&v["oy"]), v["r"].as_i64().unwrap_or(0).rem_euclid(4));
        if z <= 0.0 { continue; }
        let own = match b["칸꾸밈"]["fit"].as_str() { Some("다 보이기") => Some(true), Some("채우기") => Some(false), _ => None };
        let (bw, bh) = match crate::doc::mm_of(&b["mm"]) { Some(m) => (m[2], m[3].max(0.5)), None => (grid.ww(b["n"].as_i64().unwrap_or(1)), grid.hh(b["m"].as_i64().unwrap_or(1)).max(5.0)) };
        let Some(sp) = b.get_mut("그림").and_then(|s| s.as_object_mut()) else { continue };
        if let Some(o) = v["원본"].as_object() {
            for f in KEEP { match o.get(f) { Some(x) => { sp.insert(f.into(), x.clone()); } None => { sp.shift_remove(f); } } }
        } else {
            let c = match sp.get("자르기").and_then(|x| x.as_array()) { None => FULL, Some(a) => { let c: Vec<f64> = a.iter().map(fv).collect(); let Ok(c) = <[f64; 4]>::try_from(c) else { continue }; c } };
            let contained = sp.get("맞춤").and_then(|x| x.as_str()) == Some("contain");
            let at = sp.get("위치").and_then(|x| x.as_str()).and_then(|s| { let mut i = s.split_whitespace().map(|x| x.trim_end_matches('%').parse::<f64>().ok()); Some((i.next()??, i.next()??)) });
            let mut whole = sp.clone();
            whole.shift_remove("자르기");
            let Some((o, contain)) = guess(&Look { bw, bh, z, ox, oy }, &c, contained, at, own, ratio(&Value::Object(whole)).filter(|x| *x > 0.0)) else { continue };
            // 굳힌 값은 돌린 뒤의 것 → 돌리기 전으로
            sp.insert("자르기".into(), if o == FULL { json!([0, 0, 1, 1]) } else { json!(o) });
            crate::util::turn_spec(sp, 4 - r);
            if o == FULL { sp.insert("자르기".into(), json!([0, 0, 1, 1])); }
            sp.insert("맞춤".into(), json!(if contain && own.is_none() { "contain" } else { "cover" }));
            sp.shift_remove("위치"); // 처음의 「위치」는 예전 저장본에 남아 있지 않음
        }
        let k = format!("{}_{}", p, i);
        out.insert(k.clone(), view(&k, z, ox, oy, r));
    }
    out
}

#[cfg(test)]
mod t {
    use super::*;
    use crate::{bake, doc::load_value_with, PasDoc};
    /// 그림 파일 비율 1.5 (돌리면 뒤집힘)
    fn ratio(sp: &Value) -> Option<f64> {
        let c: Vec<f64> = sp["자르기"].as_array().map(|a| a.iter().map(fv).collect()).unwrap_or(FULL.to_vec());
        let w = if sp["돌리기"].as_i64().unwrap_or(0) % 180 != 0 { 1.0 / 1.5 } else { 1.5 };
        Some((c[2] - c[0]) * w / (c[3] - c[1]))
    }
    /// 화면이 저장한 문서처럼: 배치표는 굳힌 것, 편집은 바탕 기준. origin = 새 저장본(「원본」을 곁들임)
    fn saved(spec: Value, view: Value, sty: Value, origin: bool) -> Value {
        let mut b = json!({"k": "img", "label": "그림", "c": 0, "n": 6, "r": 0, "m": 8, "mm": [20.0, 45.0, 170.0, 220.0], "그림": spec});
        if !sty.is_null() { b["칸꾸밈"] = sty; }
        let v = json!({"PAS문서": 1, "판번호": 1, "배치표": {"판": crate::doc::blank("t")["배치표"]["판"], "프로젝트": {}, "쪽": [{"이름": "가", "구역": "C", "블록": [b]}]}, "그림": {}, "기록": []});
        let mut d = crate::doc::load_value(v, "t").unwrap().doc;
        let mut w = view; w["src"] = json!("0_0");
        d.v["편집"]["view"]["0_0"] = w;
        let plan = bake::bake(&d, &ratio).0;
        let mut o = d.v.clone();
        if origin { o["편집"]["view"]["0_0"]["원본"] = super::origin(&d.plan()["쪽"][0]["블록"][0]["그림"]); }
        o["배치표"] = plan;
        o["바탕"] = json!({"지문": "바탕", "이름": "가.folc"});
        o
    }
    fn open(v: Value) -> PasDoc { load_value_with(v, "t", &ratio).unwrap().doc }
    fn spec(d: &PasDoc) -> Value { d.plan()["쪽"][0]["블록"][0]["그림"].clone() }
    fn same(d: &PasDoc, was: &Value, view: &Value, t: &str) {
        let s = spec(d);
        assert_eq!(s["맞춤"].as_str().unwrap_or("cover"), was["맞춤"].as_str().unwrap_or("cover"), "{t} 맞춤 {s}");
        let c = |v: &Value| v["자르기"].as_array().map(|a| a.iter().map(fv).collect::<Vec<_>>()).unwrap_or(FULL.to_vec());
        for (a, b) in c(&s).iter().zip(c(was)) { assert!((a - b).abs() < 0.002, "{t} 자르기 {s} ≠ {was}"); }
        assert_eq!(s["돌리기"].as_i64().unwrap_or(0), was["돌리기"].as_i64().unwrap_or(0), "{t} {s}");
        for f in ["z", "ox", "oy"] { assert_eq!(fv(&d.ed()["view"]["0_0"][f]), fv(&view[f]), "{t} {f}"); }
        assert_eq!(d.ed()["view"]["0_0"]["r"].as_i64().unwrap_or(0), view["r"].as_i64().unwrap_or(0), "{t}");
    }
    fn cases() -> Vec<(&'static str, Value, Value)> {
        let own = json!([0.014, 0.01, 1.0, 0.953]);
        vec![
            ("줄임", json!({"파일": "a.jpg", "맞춤": "cover", "위치": "47% 50%"}), json!({"z": 0.41, "ox": 0.45, "oy": 0.52})),
            ("맞춤 contain을 줄임", json!({"파일": "a.jpg", "맞춤": "contain"}), json!({"z": 0.41, "ox": 0.25, "oy": 0.3})),
            ("원본 자르기가 있는 그림을 줄임", json!({"파일": "a.jpg", "자르기": own, "맞춤": "cover"}), json!({"z": 0.5, "ox": 0.6, "oy": 0.46})),
            ("줄여서 칸 밖으로", json!({"파일": "a.jpg", "맞춤": "cover", "위치": "53% 50%"}), json!({"z": 0.405, "ox": 0.62, "oy": 1.2})),
            ("원본 자르기가 있는 그림을 줄여서 밖으로", json!({"파일": "a.jpg", "자르기": own, "맞춤": "cover"}), json!({"z": 0.45, "ox": 0.95, "oy": 0.5})),
            ("그대로 두고 밖으로", json!({"파일": "a.jpg", "맞춤": "cover"}), json!({"z": 1.0, "ox": 1.1, "oy": 0.5})),
            ("칸에 꼭 맞는 자르기를 조금 옮김", json!({"파일": "a.jpg", "자르기": [0.348, 0.1, 0.78, 0.9385], "맞춤": "cover"}), json!({"z": 1.0, "ox": 0.497, "oy": 0.499})),
            ("돌리고 줄임", json!({"파일": "a.jpg", "자르기": own, "맞춤": "cover"}), json!({"z": 0.5, "ox": 0.6, "oy": 0.46, "r": 1})),
        ]
    }
    #[test]
    fn shrunk_comes_back() {
        for (t, sp, view) in cases() {
            for origin in [true, false] {
                let t = format!("{t} (원본 {origin})");
                let d = open(saved(sp.clone(), view.clone(), Value::Null, origin));
                same(&d, &sp, &view, &t);
                if origin { assert_eq!(spec(&d), sp, "{t}"); }
                // 화면으로 펼치는 배치표: 원본 그림 + 「보기」
                let b = bake::bake_open(&d)["쪽"][0]["블록"][0].clone();
                assert_eq!((&b["그림"], fv(&b["보기"]["z"])), (&spec(&d), fv(&view["z"])), "{t}");
                // 명령줄이 저장한 것을 또 열어도 그대로
                let e = open(d.v.clone());
                assert_eq!((spec(&e), e.ed()["view"].clone()), (spec(&d), d.ed()["view"].clone()), "{t}");
            }
        }
    }
    #[test]
    fn zoomed_and_fit_come_back() {
        for origin in [true, false] {
            let (sp, v) = (json!({"파일": "a.jpg", "맞춤": "cover"}), json!({"z": 2.0, "ox": 0.5, "oy": 0.45}));
            same(&open(saved(sp.clone(), v.clone(), Value::Null, origin)), &sp, &v, "키움");
            let (sp, v) = (json!({"파일": "a.jpg", "맞춤": "contain"}), json!({"z": 4.0, "ox": 0.5, "oy": 0.45}));
            same(&open(saved(sp.clone(), v.clone(), Value::Null, origin)), &sp, &v, "contain을 키움");
        }
    }
    /// 원본 자르기를 되짚을 수 없으면(키운 그림) 굳힌 그대로: 보이는 것은 화면과 같음
    #[test]
    fn own_crop_is_kept() {
        let v = saved(json!({"파일": "a.jpg", "자르기": [0.0, 0.0, 0.5, 1.0], "맞춤": "cover"}), json!({"z": 1.5, "ox": 0.5, "oy": 0.5}), Value::Null, false);
        let d = open(v.clone());
        assert_eq!(spec(&d), v["배치표"]["쪽"][0]["블록"][0]["그림"]);
        assert_eq!(d.ed()["view"], json!({}));
    }
    #[test]
    fn null_view_is_first_state() {
        let mut d = open(saved(json!({"파일": "a.jpg", "맞춤": "cover", "위치": "47% 50%"}), json!({"z": 0.5, "ox": 0.5, "oy": 0.5}), Value::Null, true));
        crate::cmd::apply(&mut d, &json!({"명령": "칸.보기", "칸": "0_0", "z": null, "ox": null, "oy": null}), "시험", "t").unwrap();
        assert!(d.ed()["view"].get("0_0").is_none(), "{}", d.ed()["view"]);
        assert_eq!(spec(&d)["위치"], "47% 50%");
        crate::cmd::apply(&mut d, &json!({"명령": "칸.보기", "칸": "0_0", "z": 2}), "시험", "t").unwrap();
        assert_eq!(d.ed()["view"]["0_0"]["z"], json!(2.0));
    }
}
