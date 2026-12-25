// v2.6.12 — 작가님 2026-12-20 「현황그림높이를 조절했더니 글이 다 사라졋어」
// Claude가 넣은 복합 칸(틀과 다른 자리 · 손봄 표시 없음)에서 값을 바꿔도 글이 남는지
use serde_json::{json, Value};
#[test]
fn height_change_keeps_claude_text() {
    let old: Value = serde_json::from_str(include_str!("fixture_issue_list_claude.json")).unwrap();
    let def = old["프리셋"]["정의"].clone();
    let mut vals = old["프리셋"]["값"].clone();
    vals["그림"] = json!(40);
    let d = pas_core::preset::make_dat(&def, &vals, Some(&old));
    let texts: Vec<String> = d["칸"].as_array().unwrap().iter().map(|x| x["text"].as_str().unwrap_or("").to_string()).collect();
    for want in ["설계 의도 지키기", "일정은 거꾸로", "기록으로 남기기", "단계별 작업 계획의 주안점"] {
        assert!(texts.iter().any(|t| t.starts_with(want)), "{} 사라짐: {:?}", want, texts);
    }
    assert!(d.get("못옮김").is_none(), "{:?}", d.get("못옮김"));
}
