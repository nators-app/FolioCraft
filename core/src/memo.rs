//! v2.6.28 프로젝트 기억 — 작가 결정 · 도장 답 · 사실 값과 출처를 사람이 읽는 .md 파일로
//! 자리: 문서 폴더 「기억\」 — 「공통.md」 · 「프로젝트_01.md」 · AI가 남기자고 한 것은 「후보.md」
//! 파일을 손으로 고쳐도 되게: 항목은 「## 제목」부터 다음 「## 」 앞까지, 고치지 않은 항목의 글은 글자 그대로 둠
use serde_json::{json, Value};

pub const DIR: &str = "기억";
pub const PENDING: &str = "후보.md";
pub const KINDS: [&str; 3] = ["작가 결정", "도장 답", "사실"];
/// 한 항목의 본문 · 한 파일의 항목 수
pub const TEXT_MAX: usize = 500;
pub const ITEM_MAX: usize = 200;

#[derive(Clone, Debug, Default)]
pub struct Entry { pub id: String, pub kind: String, pub project: String, pub title: String, pub text: String, pub source: String, pub when: String, pub who: String }

pub fn project_ok(p: &str) -> bool { p == "공통" || (!p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit())) }
pub fn file_of(project: &str) -> String { if project == "공통" { "공통.md".into() } else { format!("프로젝트_{}.md", project) } }
fn line(s: &str, n: usize) -> String { s.split(['\r', '\n']).map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ").chars().take(n).collect() }

/// 화면 · AI가 준 값을 다듬음
pub fn clean(v: &Value) -> Result<Entry, String> {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let text = s("text").replace('\r', "").trim().to_string();
    if text.is_empty() { return Err("기억할 내용이 비어 있습니다".into()); }
    if text.chars().count() > TEXT_MAX { return Err(format!("기억 하나는 {}자까지입니다 — 나눠서 적어 주세요", TEXT_MAX)); }
    let mut title = line(&s("title"), 60);
    if title.is_empty() { title = line(&text, 30); }
    let kind = if KINDS.contains(&s("kind").as_str()) { s("kind") } else { KINDS[0].to_string() };
    let project = if s("project").is_empty() { "공통".to_string() } else { s("project") };
    if !project_ok(&project) { return Err("프로젝트는 「공통」이나 번호(01 …)입니다".into()); }
    Ok(Entry { id: s("id"), kind, project, title, text, source: line(&s("source"), 200), when: line(&s("when"), 40), who: line(&s("who"), 40) })
}

const KEYS: [&str; 6] = ["- 번호:", "- 갈래:", "- 프로젝트:", "- 출처:", "- 때:", "- 적은이:"];
pub fn block(e: &Entry) -> String {
    let vals = [&e.id, &e.kind, &e.project, &e.source, &e.when, &e.who];
    let mut s = format!("## {}\n", e.title);
    for (k, v) in KEYS.iter().zip(vals) { s += &format!("{} {}\n", k, v); }
    s.push('\n');
    for l in e.text.split('\n') { s += &format!("> {}\n", l); }
    s.push('\n');
    s
}
/// 손으로 더 적어 둔 줄 (알아보지 못하는 줄)은 고쳐 써도 남김
pub fn rewrite(old: &str, e: &Entry) -> String {
    let extra: Vec<&str> = old.lines().skip(1).filter(|l| !l.trim().is_empty() && !l.starts_with('>') && !KEYS.iter().any(|k| l.starts_with(k))).collect();
    let mut s = block(e);
    if !extra.is_empty() { s.pop(); s += "\n"; for l in extra { s += l; s.push('\n'); } s.push('\n'); }
    s
}
/// (앞머리, 항목 글들)
pub fn split(text: &str) -> (String, Vec<String>) {
    let (mut head, mut items): (String, Vec<String>) = (String::new(), vec![]);
    for l in text.trim_start_matches('\u{feff}').split_inclusive('\n') {
        if l.starts_with("## ") { items.push(l.to_string()); }
        else if let Some(x) = items.last_mut() { x.push_str(l); }
        else { head.push_str(l); }
    }
    (head, items)
}
pub fn join(head: &str, items: &[String]) -> String {
    let mut s = head.to_string();
    for i in items { if !s.is_empty() && !s.ends_with('\n') { s.push('\n'); } s.push_str(i); }
    s
}
pub fn read(block: &str) -> Entry {
    let mut e = Entry::default();
    let mut body = vec![];
    for (n, l) in block.lines().enumerate() {
        if n == 0 { e.title = l.trim_start_matches('#').trim().to_string(); continue; }
        if let Some(b) = l.strip_prefix('>') { body.push(b.strip_prefix(' ').unwrap_or(b)); continue; }
        for (i, k) in KEYS.iter().enumerate() {
            if let Some(v) = l.strip_prefix(k) {
                let v = v.trim().to_string();
                match i { 0 => e.id = v, 1 => e.kind = v, 2 => e.project = v, 3 => e.source = v, 4 => e.when = v, _ => e.who = v }
            }
        }
    }
    // 손으로 「>」 없이 적은 항목도 내용으로
    e.text = if body.is_empty() { block.lines().skip(1).filter(|l| !KEYS.iter().any(|k| l.starts_with(k))).collect::<Vec<_>>().join("\n").trim().to_string() } else { body.join("\n") };
    e
}
pub fn json_of(e: &Entry) -> Value { json!({"id": e.id, "kind": e.kind, "project": e.project, "title": e.title, "text": e.text, "source": e.source, "when": e.when, "who": e.who}) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_hand_lines_stay() {
        let e = clean(&json!({"text": "표지는 흰 바탕\n## 가짜 제목", "kind": "사실", "project": "02", "source": "감리일지 3쪽"})).unwrap();
        let mut e = e; e.id = "m1".into();
        let file = join("# 프로젝트 02\n\n", &[block(&e), "## 손으로 적음\n그냥 줄\n".to_string()]);
        let (head, items) = split(&file);
        assert_eq!(items.len(), 2, "본문 속 「## 」는 새 항목이 아님");
        let r = read(&items[0]);
        assert_eq!((r.id.as_str(), r.text.as_str(), r.source.as_str()), ("m1", "표지는 흰 바탕\n## 가짜 제목", "감리일지 3쪽"));
        assert_eq!(read(&items[1]).text, "그냥 줄");
        assert_eq!(join(&head, &items), file, "안 고치면 글자 그대로");
        let kept = rewrite(&format!("{}- 내 메모: 남길 줄\n", items[0]), &r);
        assert!(kept.contains("- 내 메모: 남길 줄"));
        assert_eq!(read(&kept).text, r.text);
    }
    #[test]
    fn refuses_bad() {
        assert!(clean(&json!({"text": " "})).is_err());
        assert!(clean(&json!({"text": "가", "project": "../x"})).is_err());
        assert!(clean(&json!({"text": "가".repeat(501)})).is_err());
    }
}
