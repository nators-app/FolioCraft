//! 읽을 때 바로잡기 (v2.6.22) — 값 하나가 망가져도 문서가 열리게. 바른 문서는 그대로 둠
use crate::util::*;
use serde_json::{json, Value};

/// 판 값: 화면이 멈추는 큰 수 · 0 · 음수를 그릴 수 있는 범위로
pub fn clamp_pan(p: &mut Value) {
    if !p.is_object() { return; }
    for (k, a, b, d) in [("w", 50.0, 2000.0, 297.0), ("h", 50.0, 2000.0, 210.0)] {
        match p[k].as_f64() { Some(f) if (a..=b).contains(&f) => {} Some(f) if f > b => p[k] = json!(b), _ => if p.get(k).is_some() { p[k] = json!(d); } }
    }
    for k in ["cols", "rows", "rows원래"] {
        if p.get(k).is_none() { continue; }
        match p[k].as_f64() { Some(f) if (1.0..=200.0).contains(&f) => {} Some(f) if f > 200.0 => p[k] = json!(200), _ => p[k] = json!(12) }
    }
}
/// 모양이 틀린 자리(목록이어야 할 곳에 글 …)를 빈 것으로 — 명령을 쓸 때 멈추지 않게
pub fn shapes(v: &mut Value) {
    let i = &mut v["통합정보"];
    for k in ["글자스타일", "인적사항항목", "묶음"] { if i.get(k).map(|x| !x.is_array()).unwrap_or(false) { i[k] = json!([]); } }
    for k in ["인적사항", "프로젝트정보", "글꼴", "칸스타일"] { if i.get(k).map(|x| !x.is_object()).unwrap_or(false) { i[k] = json!({}); } }
    for k in ["글자스타일", "인적사항항목", "묶음"] { if let Some(a) = i[k].as_array_mut() { a.retain(|x| x.is_object()); } }
    if let Some(o) = i["프로젝트정보"].as_object_mut() { o.retain(|_, x| x.is_object()); }
    if let Some(c) = i.get("색프리셋") {
        let ok = c.is_object() && c["목록"].as_array().map(|a| a.iter().all(|x| x.is_object())).unwrap_or(c["목록"].is_null()) && (c["묶음"].is_object() || c["묶음"].is_null());
        if !ok { if let Some(o) = i.as_object_mut() { o.shift_remove("색프리셋"); } }
    }
    let e = &mut v["편집"];
    if e.get("그림목록").map(|x| !x.is_object()).unwrap_or(false) { e["그림목록"] = json!({}); }
    if e.get("도장").map(|x| !x.is_array()).unwrap_or(false) { if let Some(o) = e.as_object_mut() { o.shift_remove("도장"); } }
    if !(e["pan"].is_object() || e["pan"].is_null()) { e["pan"] = Value::Null; }
    for k in ["sty", "dat"] { if let Some(o) = e[k].as_object_mut() { o.retain(|_, x| x.is_object()); } }
    for d in e["dat"].as_object_mut().into_iter().flat_map(|o| o.values_mut()) {
        if sv(&d["종류"]) == "복합" && !d["칸"].is_array() { d["칸"] = json!([]); }
        for k in ["프리셋", "셀꾸밈"] { if d.get(k).map(|x| !x.is_object() && !x.is_null()).unwrap_or(false) { if let Some(o) = d.as_object_mut() { o.shift_remove(k); } } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmd::apply;
    #[test]
    fn broken_places_do_not_stop() {
        let plan = json!({"판": {"w": 0, "h": 1e12, "rows": 100000000u64, "cols": -3}, "쪽": [{"이름": "가", "블록": [{"k": "txt", "label": "a", "c": 0, "n": 1, "r": 0, "m": 1}]}]});
        let v = json!({"PAS문서": 1, "배치표": plan, "편집": {"pan": "글", "dat": {"0_0": {"종류": "복합", "칸": 3, "프리셋": 1}}, "그림목록": [1]},
            "통합정보": {"글자스타일": {}, "인적사항": [], "글꼴": 3, "색프리셋": [1], "칸스타일": 1, "묶음": 1, "프로젝트정보": {"01": 3}, "인적사항항목": "x"}});
        let mut d = crate::doc::load_value(v, "t").unwrap().doc;
        let g = d.pan_eff();
        assert_eq!((g["w"].as_f64(), g["h"].as_f64(), g["rows"].as_i64(), g["cols"].as_i64()), (Some(297.0), Some(2000.0), Some(200), Some(12)));
        for c in [json!({"명령": "글자스타일.정의", "이름": "a", "값": {}}), json!({"명령": "인적사항.값", "키": "이름", "값": "x"}), json!({"명령": "글꼴.자주", "목록": ["A"]}), json!({"명령": "색.프리셋", "이름": "a"}), json!({"명령": "칸.그림", "칸": "0_0", "그림": {"파일": "a.jpg"}}), json!({"명령": "칸.나눔", "칸": "0_0", "줄": null}),
            json!({"명령": "프로젝트.정보", "번호": "01", "값": {"설명": "x"}}), json!({"명령": "인적사항.항목", "할일": "추가", "키": "a"})] { let _ = apply(&mut d, &c, "Claude", "t"); }
        crate::check::check(&d, None); d.summary();
    }
    #[test]
    fn good_pan_is_untouched() { let p = json!({"w": 297, "h": 210.5, "cols": 12, "rows": 24}); let mut q = p.clone(); clamp_pan(&mut q); assert_eq!(p, q); }
}
