//! v2.6.20 내보낼 범위를 페이지 목록으로 — 화면 인쇄 · 명령줄 · AI 도구가 같이 씀.
//! `all`(뺀 묶음 제외) · `bundle:<묶음 이름>` · `page:3,5-8`(1부터). 없는 페이지 · 묶음 · 모르는 글은 까닭을 돌려줌(빈 종이가 나오지 않게).
use serde_json::Value;

fn s(v: &Value) -> String { match v { Value::String(t) => t.trim().to_string(), Value::Number(n) => n.to_string(), _ => String::new() } }

/// 통합정보에서 「빼기」(또는 지운) 묶음들의 구역 이름 (C · E · P01 …)
pub fn dropped_zones(set: &Value) -> Vec<String> {
    let mut out = vec![];
    for b in set["묶음"].as_array().into_iter().flatten().filter(|b| matches!(b["상태"].as_str(), Some("빼기" | "지움"))) {
        match b["종류"].as_str().unwrap_or("") {
            "공통" => out.push("C".to_string()),
            "마무리" => out.push("E".to_string()),
            _ => {
                let no = s(&b["연번"]);
                if let Ok(n) = no.trim_start_matches('P').parse::<u32>() { out.push(format!("P{:02}", n)); }
                if !no.is_empty() { out.push(no); }
            }
        }
    }
    out
}
/// 이 페이지가 그 묶음인지 (페이지의 「묶음」 글 · 「구역」 둘 다 봄)
fn in_bundle(plan: &Value, p: usize, name: &str) -> bool {
    let short = |t: &str| t.split(" · ").next().unwrap_or(t).trim().to_string();
    let (b, z) = (s(&plan["쪽"][p]["묶음"]), s(&plan["쪽"][p]["구역"]));
    b == name || z == name || b.starts_with(&format!("{} ", name)) || (!b.is_empty() && short(&b) == short(name)) || crate::pal::page_bundle(plan, p) == name
}

/// 범위 글 → 페이지들 (0부터, 겹치지 않게). `set` = 통합정보
pub fn pages(plan: &Value, set: &Value, range: &str) -> Result<Vec<usize>, String> {
    let n = plan["쪽"].as_array().map(|a| a.len()).unwrap_or(0);
    if n == 0 { return Err("문서에 페이지가 없습니다".into()); }
    let r = range.trim();
    if r == "all" {
        let drop = dropped_zones(set);
        let v: Vec<usize> = (0..n).filter(|p| !drop.contains(&s(&plan["쪽"][*p]["구역"]))).collect();
        return if v.is_empty() { Err("모든 묶음이 「빼기」라서 내보낼 페이지가 없습니다".into()) } else { Ok(v) };
    }
    if let Some(b) = r.strip_prefix("bundle:").map(|b| b.trim()) {
        let v: Vec<usize> = if b.is_empty() { vec![] } else { (0..n).filter(|p| in_bundle(plan, *p, b)).collect() };
        if !v.is_empty() { return Ok(v); }
        let mut names: Vec<String> = vec![];
        for p in 0..n { let k = crate::pal::page_bundle(plan, p); if !names.contains(&k) { names.push(k); } }
        return Err(format!("「{}」 묶음은 없습니다 (있는 묶음: {})", b, names.join(" · ")));
    }
    if let Some(list) = r.strip_prefix("page:") {
        let mut v: Vec<usize> = vec![];
        for part in list.split(',').map(|x| x.trim()).filter(|x| !x.is_empty()) {
            let num = |t: &str| t.trim().parse::<usize>().map_err(|_| format!("페이지 번호를 읽지 못했습니다: 「{}」 (예: page:3,5-8)", part));
            let (a, b) = match part.split_once('-') { Some((a, b)) => (num(a)?, num(b)?), None => { let x = num(part)?; (x, x) } };
            for x in [a, b] { if x < 1 || x > n { return Err(format!("{}페이지는 없습니다 (1~{})", x, n)); } }
            if a > b { return Err(format!("페이지 범위의 앞뒤가 바뀌었습니다: 「{}」", part)); }
            for x in a..=b { if !v.contains(&(x - 1)) { v.push(x - 1); } }
        }
        return if v.is_empty() { Err("페이지 번호를 적어 주세요 (예: page:3,5-8)".into()) } else { Ok(v) };
    }
    Err(format!("모르는 범위입니다: 「{}」 — all · bundle:<묶음 이름> · page:<번호> (예: page:3,5-8)", r))
}
/// 페이지들 → `page:1,2,…`
pub fn as_pages(v: &[usize]) -> String { format!("page:{}", v.iter().map(|p| (p + 1).to_string()).collect::<Vec<_>>().join(",")) }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn range_is_checked() {
        let plan = json!({"쪽": [{"구역": "C", "묶음": "공통"}, {"구역": "P01", "묶음": "P01 · 집"}, {"구역": "P01", "묶음": "P01 · 집"}, {"구역": "P02", "묶음": "P02 · 상가"}, {"구역": "E", "묶음": "마무리"}]});
        let set = json!({"묶음": [{"종류": "프로젝트", "연번": "2", "상태": "빼기"}, {"종류": "마무리", "상태": "쓰기"}]});
        let f = |r: &str| pages(&plan, &set, r);
        assert_eq!(f("all"), Ok(vec![0, 1, 2, 4]));
        assert_eq!(f("bundle:P01"), Ok(vec![1, 2]));
        assert_eq!(f("bundle:P01 · 집"), Ok(vec![1, 2]));
        assert_eq!(f("bundle:P02"), Ok(vec![3]), "뺀 묶음도 그 묶음만은 나옴");
        assert_eq!(f("bundle:마무리"), Ok(vec![4]));
        assert_eq!(f("page:3, 1-2,2"), Ok(vec![2, 0, 1]));
        for bad in ["page:99", "page:0", "page:", "page:x", "page:3-1", "page:2-9", "bundle:없는묶음", "bundle:", "엉뚱", ""] { assert!(f(bad).is_err(), "{}", bad); }
        assert_eq!(f("page:99").unwrap_err(), "99페이지는 없습니다 (1~5)");
        assert!(pages(&json!({}), &set, "all").is_err());
        assert_eq!(as_pages(&[2, 0]), "page:3,1");
    }
}
