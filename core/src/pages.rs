//! v2.6.14 페이지 차례 — 넣기 · 복제 · 빼기 · 옮기기 · 이름을 목록 하나로 (배치표에 굳힌 뒤에)
use crate::util::sv;
use serde_json::{json, Value};

/// list = [{"쪽": 원래 쪽(0부터)} | {"빈": 모양을 이어받을 쪽}] + 선택 「이름」「묶음」「구역」「프로젝트」(새 프로젝트의 첫 페이지). 목록에 없는 쪽은 빠지고, 두 번 나오면 복제.
pub fn arrange(plan: &mut Value, list: &[Value]) -> Result<String, String> {
    let old = plan["쪽"].as_array().cloned().ok_or("배치표에 쪽이 없습니다")?;
    if list.is_empty() { return Err("페이지가 하나도 남지 않습니다".into()); }
    let mut used = vec![0usize; old.len()];
    let (mut out, mut fresh) = (vec![], 0);
    for it in list {
        let (i, blank) = match (it["쪽"].as_u64(), it["빈"].as_u64()) { (Some(i), _) => (i as usize, false), (_, Some(i)) => (i as usize, true), _ => return Err("「쪽」이나 「빈」이 필요합니다".into()) };
        let mut p = old.get(i).cloned().ok_or(format!("{}번째 페이지가 없습니다", i + 1))?;
        if blank {
            fresh += 1;
            p["블록"] = json!([]);
            p["이름"] = json!("새 페이지"); p["대제목"] = json!("새 페이지"); p["헤더"] = json!(true);
            if let Some(o) = p.as_object_mut() { for k in ["잠금", "메모", "대제목출처"] { o.shift_remove(k); } }
            if let Some(o) = p["머리"].as_object_mut() { for k in ["글", "부", "숨김"] { o.shift_remove(k); } }
        } else {
            used[i] += 1;
            // 복제한 페이지의 칸은 새 이름표를 받게 (이름표는 문서에서 하나씩)
            if used[i] > 1 { for b in p["블록"].as_array_mut().into_iter().flatten() { if let Some(o) = b.as_object_mut() { o.shift_remove("이름표"); } } }
        }
        for k in ["이름", "묶음"] { if let Some(t) = it[k].as_str().filter(|t| !t.trim().is_empty()) { p[k] = json!(t); if blank && k == "이름" { p["대제목"] = json!(t); } } }
        // 묶음을 옮기면 그 묶음의 구역(프로젝트)도 따라감
        if let Some(m) = it["묶음"].as_str() { if let Some(q) = old.iter().find(|q| sv(&q["묶음"]) == m) { p["구역"] = q["구역"].clone(); } }
        if let Some(s) = it["구역"].as_str().filter(|s| !s.is_empty()) { p["구역"] = json!(s); }
        out.push(p);
    }
    // 새 프로젝트: 배치표에 없으면 「프로젝트」 값과 묶음 한 줄을 더함 (이미 있는 형식의 값)
    //  이미 있으면 적어 온 값(이름 · 색)으로 고침. 묶음 이름이 바뀌어 아무 페이지도 쓰지 않게 된 묶음 줄은 새 이름으로
    for (it, p) in list.iter().zip(&out) {
        let (Some(info), sec, grp) = (it["프로젝트"].as_object(), sv(&p["구역"]), sv(&p["묶음"])) else { continue };
        if !sec.starts_with('P') { continue; }
        if let Some(o) = plan["프로젝트"].as_object_mut() {
            let had = o.entry(sec).or_insert_with(|| Value::Object(info.clone()));
            if let Some(h) = had.as_object_mut() { for (k, v) in info { h.insert(k.clone(), v.clone()); } }
        }
        if let Some(ms) = plan["묶음"].as_array_mut() {
            let was = it["쪽"].as_u64().or_else(|| it["빈"].as_u64()).and_then(|i| old.get(i as usize)).map(|q| sv(&q["묶음"])).unwrap_or_default();
            if !grp.is_empty() && !ms.iter().any(|m| sv(&m["이름"]) == grp) {
                if !was.is_empty() && !out.iter().any(|q| sv(&q["묶음"]) == was) { if let Some(m) = ms.iter_mut().find(|m| sv(&m["이름"]) == was) { m["이름"] = json!(grp); continue; } }
                let at = ms.iter().position(|m| sv(&m["종류"]) == "마무리").unwrap_or(ms.len());
                ms.insert(at, json!({"이름": grp, "종류": "프로젝트", "쪽": 0}));
            }
        }
    }
    // 검수 도장도 페이지를 따라감 (복제한 페이지에는 붙이지 않음)
    if let Some(ds) = plan["도장"].as_array().cloned() {
        let to = |i: u64| list.iter().position(|it| it["쪽"].as_u64() == Some(i));
        let v: Vec<Value> = ds.into_iter().filter_map(|mut d| {
            let k = sv(&d["칸"]);
            let i = k.split_once('_').and_then(|x| x.0.parse().ok()).or_else(|| d["쪽"].as_u64())?;
            let n = to(i)?;
            d["쪽"] = json!(n);
            if let Some((_, b)) = k.split_once('_') { d["칸"] = json!(format!("{}_{}", n, b)); }
            Some(d)
        }).collect();
        plan["도장"] = Value::Array(v);
    }
    let gone = used.iter().filter(|n| **n == 0).count();
    let dup: usize = used.iter().map(|n| n.saturating_sub(1)).sum();
    // 묶음 목록의 쪽 수를 새로 셈
    if let Some(ms) = plan["묶음"].as_array_mut() { for m in ms { let n = sv(&m["이름"]); if m["쪽"].is_number() { m["쪽"] = json!(out.iter().filter(|p| sv(&p["묶음"]) == n).count()); } } }
    let n = out.len();
    plan["쪽"] = Value::Array(out);
    Ok(format!("페이지 {}장 (새로 {} · 복제 {} · 뺌 {})", n, fresh, dup, gone))
}
/// 머리말 편집에서 직접 그은 선(도형 칸)의 이름
pub const HEAD_LINE: &str = "머리말 선";
/// 새 빈 페이지에 공통 머리말 선을 넣을 때 쓸 칸들. from = 페이지를 더하기 전 배치표(고친 것이 굳은 것).
/// 공통 = 머리말이 있는 페이지 가운데 선 모양(자리 · 그림)이 가장 많은 것. 가장 많은 것이 「선 없음」이면 빈 목록
pub fn head_lines(from: &Value) -> Vec<Value> {
    let head = |p: &Value| (p["헤더"].as_bool() == Some(true) || p["머리"]["넣기"].as_bool() == Some(true)) && p["머리"]["숨김"].as_bool() != Some(true);
    let mut seen: Vec<(Vec<String>, usize, Vec<Value>)> = vec![];
    for p in from["쪽"].as_array().into_iter().flatten().filter(|p| head(p)) {
        let lines: Vec<Value> = p["블록"].as_array().into_iter().flatten().filter(|b| sv(&b["label"]) == HEAD_LINE).cloned().collect();
        let mut sig: Vec<String> = lines.iter().map(|b| format!("{}{}", b["mm"], b["자료"]["svg"])).collect();
        sig.sort();
        match seen.iter_mut().find(|x| x.0 == sig) { Some(x) => x.1 += 1, None => seen.push((sig, 1, lines)) }
    }
    let mut best: Option<(Vec<String>, usize, Vec<Value>)> = None;
    for x in seen { if best.as_ref().map(|b| x.1 > b.1).unwrap_or(true) { best = Some(x); } }
    best.map(|b| b.2).unwrap_or_default()
}
/// plan의 fresh 페이지(새 빈 페이지)에 from의 공통 머리말 선을 넣음. 이미 선이 있는 페이지는 그대로. 문서 형식은 그대로(보통 도형 칸)
pub fn give_head_lines(plan: &mut Value, from: &Value, fresh: &[usize]) {
    let lines = head_lines(from);
    if lines.is_empty() { return; }
    for &p in fresh {
        let Some(bs) = plan["쪽"].get_mut(p).and_then(|pg| pg["블록"].as_array_mut()) else { continue };
        if bs.iter().any(|b| sv(&b["label"]) == HEAD_LINE) { continue; }
        for l in &lines { let mut b = l.clone(); if let Some(o) = b.as_object_mut() { o.shift_remove("이름표"); } bs.push(b); }
    }
}
/// 페이지를 넣고 뺀 뒤 통합정보 묶음의 「장수」를 맞춤 — 적어 둔 수가 바꾸기 전 페이지 수와 같던 묶음만 (작가님이 따로 적은 수는 그대로)
pub fn recount(set: &mut Value, before: &Value, after: &Value) {
    // 총쪽수가 바꾸기 전 페이지 수와 같았으면 따라감 (따로 적은 수는 그대로)
    let len = |p: &Value| p["쪽"].as_array().map(|a| a.len()).unwrap_or(0) as u64;
    if set["총쪽수"].as_u64() == Some(len(before)) && len(after) > 0 { set["총쪽수"] = json!(len(after)); }
    let count = |plan: &Value, b: &Value| -> u64 {
        let kind = sv(&b["종류"]);
        let head = |s: &str| s.split(" · ").next().unwrap_or(s).to_string();
        let name = sv(&b["이름"]);
        let key = head(if name.trim().is_empty() { &kind } else { &name });
        plan["쪽"].as_array().map(|a| a.iter().filter(|p| {
            let sec = sv(&p["구역"]);
            if kind == "프로젝트" { return sec == format!("P{}", sv(&b["연번"])); }
            if sec.starts_with('P') { return false; }
            let m = sv(&p["묶음"]);
            if m.is_empty() { (kind == "공통" && sec == "C") || (kind == "마무리" && sec == "E") } else { head(&m) == key }
        }).count() as u64).unwrap_or(0)
    };
    let Some(bs) = set.get_mut("묶음").and_then(|v| v.as_array_mut()) else { return };
    for b in bs {
        let Some(n) = b["장수"].as_u64() else { continue };
        let (was, now) = (count(before, b), count(after, b));
        if n == was && now != was && now > 0 { b["장수"] = json!(now); }
    }
}
#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn new_page_gets_common_head_line() {
        let line = json!({"k": "txt", "label": HEAD_LINE, "mm": [1, 2, 3, 1], "자료": {"svg": "<line/>"}, "이름표": "T9"});
        let odd = json!({"k": "txt", "label": HEAD_LINE, "mm": [5, 5, 3, 1], "자료": {"svg": "<line/>"}});
        let from = json!({"쪽": [{"헤더": false, "블록": []}, {"헤더": false, "블록": []}, {"헤더": false, "블록": []}, {"헤더": true, "블록": [line]}, {"헤더": true, "블록": [line]}, {"헤더": true, "블록": [odd]}]});
        let mut to = from.clone();
        to["쪽"].as_array_mut().unwrap().push(json!({"헤더": true, "블록": []}));
        give_head_lines(&mut to, &from, &[6, 3, 99]);
        assert_eq!(to["쪽"][6]["블록"].as_array().unwrap().len(), 1);
        assert_eq!(to["쪽"][6]["블록"][0]["mm"], json!([1, 2, 3, 1]));
        assert!(to["쪽"][6]["블록"][0]["이름표"].is_null());
        assert_eq!(to["쪽"][3]["블록"].as_array().unwrap().len(), 1);
        assert!(head_lines(&json!({"쪽": [{"헤더": true, "블록": []}, {"헤더": true, "블록": []}, {"헤더": true, "블록": [odd]}]})).is_empty());
    }
    #[test]
    fn order_dup_blank() {
        let mut p = json!({"쪽": [{"이름": "a", "묶음": "가", "구역": "C", "블록": [{"k": "txt", "이름표": "T1"}]}, {"이름": "b", "묶음": "나", "구역": "P01", "블록": []}, {"이름": "c", "묶음": "나", "구역": "P01", "블록": []}], "묶음": [{"이름": "가", "쪽": 1}, {"이름": "나", "쪽": 2}]});
        p["도장"] = json!([{"번호": 1, "쪽": 0, "칸": "0_0", "자리": [0, 0, 1, 1]}, {"번호": 2, "쪽": 2, "자리": [1, 2, 3, 4]}]);
        let m = arrange(&mut p, &[json!({"쪽": 1}), json!({"쪽": 0}), json!({"쪽": 0, "이름": "a2", "묶음": "나"}), json!({"빈": 1})]).unwrap();
        assert_eq!(m, "페이지 4장 (새로 1 · 복제 1 · 뺌 1)");
        assert_eq!(p["쪽"][0]["이름"], "b"); assert_eq!(p["쪽"][1]["블록"][0]["이름표"], "T1"); assert!(p["쪽"][2]["블록"][0]["이름표"].is_null());
        assert_eq!(p["쪽"][2]["구역"], "P01"); assert_eq!(p["묶음"][0]["쪽"], 1); assert_eq!(p["묶음"][1]["쪽"], 3); assert_eq!(p["쪽"][3]["이름"], "새 페이지");
        assert_eq!(p["도장"], json!([{"번호": 1, "쪽": 1, "칸": "1_0", "자리": [0, 0, 1, 1]}]));
        assert!(arrange(&mut p, &[]).is_err());
    }
    #[test]
    fn new_project() {
        let mut p = json!({"프로젝트": {"P01": {"연번": "01"}}, "쪽": [{"구역": "P01", "묶음": "프로젝트1 · 가", "블록": []}, {"구역": "E", "묶음": "마무리", "블록": []}], "묶음": [{"이름": "프로젝트1 · 가", "종류": "프로젝트", "쪽": 1}, {"이름": "마무리", "종류": "마무리", "쪽": 1}]});
        let before = p.clone();
        arrange(&mut p, &[json!({"쪽": 0}), json!({"빈": 0, "묶음": "프로젝트2 · 새 프로젝트", "구역": "P02", "프로젝트": {"연번": "02", "색": "#7A4E3A"}}), json!({"쪽": 1})]).unwrap();
        assert_eq!(p["쪽"][1]["구역"], "P02"); assert_eq!(p["프로젝트"]["P02"]["색"], "#7A4E3A");
        assert_eq!(p["묶음"][1], json!({"이름": "프로젝트2 · 새 프로젝트", "종류": "프로젝트", "쪽": 1}));
        let mut set = json!({"총쪽수": 2, "묶음": []});
        recount(&mut set, &before, &p);
        assert_eq!(set["총쪽수"], 3);
    }
    #[test]
    fn rename_project() {
        let mut p = json!({"프로젝트": {"P01": {"연번": "01", "이름": "가", "색": "#111111", "연도": "2024"}}, "쪽": [{"구역": "P01", "묶음": "프로젝트1 · 가", "블록": []}], "묶음": [{"이름": "프로젝트1 · 가", "종류": "프로젝트", "쪽": 1}]});
        arrange(&mut p, &[json!({"쪽": 0, "묶음": "프로젝트1 · 나", "구역": "P01", "프로젝트": {"이름": "나", "색": "#222222"}})]).unwrap();
        assert_eq!(p["프로젝트"]["P01"], json!({"연번": "01", "이름": "나", "색": "#222222", "연도": "2024"}));
        assert_eq!(p["묶음"], json!([{"이름": "프로젝트1 · 나", "종류": "프로젝트", "쪽": 1}]));
    }
    #[test]
    fn recount_follows_pages() {
        let before = json!({"쪽": [{"구역": "C", "묶음": "공통"}, {"구역": "P01", "묶음": "프로젝트1 · 가"}, {"구역": "P01", "묶음": "프로젝트1 · 가"}]});
        let mut after = before.clone();
        arrange(&mut after, &[json!({"쪽": 0}), json!({"쪽": 1}), json!({"쪽": 2}), json!({"빈": 2})]).unwrap();
        let mut set = json!({"묶음": [{"종류": "공통", "장수": 4}, {"종류": "프로젝트", "연번": "01", "장수": 2}, {"종류": "프로젝트", "연번": "02", "장수": null}]});
        recount(&mut set, &before, &after);
        assert_eq!(set["묶음"][0]["장수"], 4); // 따로 적은 수는 그대로
        assert_eq!(set["묶음"][1]["장수"], 3);
        assert!(set["묶음"][2]["장수"].is_null());
    }
}
