//! AI가 낸 명령 묶음 거르기. 문서 글이나 그림 속 글이 AI를 속여도 여기서 막힘.
//! 코어의 잠금 검사는 「잠금」 · 「되돌리기」 명령을 그대로 통과시키므로(AI가 스스로 풀 수 있음) 이 문이 꼭 필요함.
use serde_json::Value;

/// AI가 낼 수 없는 명령
pub const NEVER: [&str; 4] = ["잠금", "되돌리기", "묶음.삭제", "도장.찍기"];
/// asked = 이번 일에서 읽은 도장 번호. 읽지도 않은 도장은 지울 수 없음
pub fn cmds(v: &Value, asked: &[u64], max: usize) -> Result<Vec<Value>, String> {
    let l: Vec<Value> = match v { Value::Array(a) => a.clone(), Value::Object(o) if o.contains_key("명령") => vec![v.clone()], _ => return Err("명령은 { } 하나 또는 [ ] 목록입니다".into()) };
    if l.is_empty() { return Err("명령이 없습니다".into()); }
    if l.len() > max { return Err(format!("한 제안에 명령은 {}개까지입니다. 페이지별로 나누세요", max)); }
    for (i, c) in l.iter().enumerate() {
        let n = c["명령"].as_str().ok_or(format!("{}번째: 「명령」 이름이 없습니다", i + 1))?;
        if NEVER.contains(&n) { return Err(format!("{}번째: 「{}」은(는) 사람만 할 수 있습니다. 잠긴 칸은 그대로 두고, 필요하면 까닭을 말로 알리세요", i + 1, n)); }
        if n == "도장.지움" { match c["번호"].as_u64() { Some(x) if asked.contains(&x) => {} _ => return Err(format!("{}번째: 이번에 읽은 도장 번호만 하나씩 지울 수 있습니다", i + 1)) } }
        if let Some(b) = bad_link(c) { return Err(format!("{}번째: 바깥 주소나 PC 파일 자리는 넣을 수 없습니다 ({})", i + 1, b)); }
    }
    // 도장만 지우고 고친 것이 없는 제안은 막음 (한 일 없이 부탁만 사라짐)
    if l.iter().all(|c| c["명령"] == "도장.지움") { return Err("고친 명령 없이 도장만 지울 수 없습니다. 글로 답할 것은 도장.답을 쓰세요".into()); }
    Ok(l)
}
/// 「파일」 · 「그림」 값에 바깥 주소 · 절대 길 · 위 폴더
fn bad_link(v: &Value) -> Option<String> {
    match v {
        Value::Object(o) => o.iter().find_map(|(k, x)| if let (true, Some(s)) = (["파일", "그림", "mk", "src"].contains(&k.as_str()), x.as_str()) {
            let l = s.trim().to_lowercase().replace('\\', "/");
            let bad = (l.contains("://") || l.starts_with('/') || l.split('/').any(|p| p == "..") || l.as_bytes().get(1) == Some(&b':')) && !l.starts_with("data:image/");
            if bad { Some(s.chars().take(40).collect()) } else { None }
        } else { bad_link(x) }),
        Value::Array(a) => a.iter().find_map(bad_link),
        _ => None,
    }
}
