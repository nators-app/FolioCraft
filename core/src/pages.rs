//! v2.6.14 페이지 차례 — 넣기 · 복제 · 빼기 · 옮기기 · 이름을 목록 하나로 (배치표에 굳힌 뒤에)
use crate::util::sv;
use serde_json::{json, Value};

/// list = [{"쪽": 원래 쪽(0부터)} | {"빈": 모양을 이어받을 쪽}] + 선택 「이름」「묶음」. 목록에 없는 쪽은 빠지고, 두 번 나오면 복제.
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
        out.push(p);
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
/// 페이지를 넣고 뺀 뒤 통합정보 묶음의 「장수」를 맞춤 — 적어 둔 수가 바꾸기 전 페이지 수와 같던 묶음만 (작가님이 따로 적은 수는 그대로)
pub fn recount(set: &mut Value, before: &Value, after: &Value) {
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
