//! v2.6.13 검수 도장 — 작가님이 쪽 위에 도장을 찍고 메모를 달아 AI에게 「여기를 봐 달라」고 보냄 (작가 결정 12-21)
//! - 저장: 편집.도장 = [{번호, 쪽, 칸?, 자리, 메모, 누가, 답?}] — 칸에 붙으면 자리는 칸 안 비율 [x, y, 너비, 높이](0~1),
//!   칸 밖이면 쪽 위 mm. 점 도장은 너비 · 높이 0
//! - 출력 · 내보내기에는 나오지 않음(화면만). AI가 고친 제안에 「도장.지움」을 함께 넣으면, 작가님이 받을 때 도장이 사라짐
//!   (작가의 말 「ai 검수가 완료되고 내가 검수내용을 적용하면 화면에서 도장을 지워주는 식으로」)
use crate::doc::PasDoc;
use crate::util::sv;
use serde_json::{json, Map, Value};

/// 도장 하나에 붙일 수 있는 그림 수 (작가 12-25 「하나의 도장에 이미지 제한은 20장 정도로 하자」)
pub const PIC_MAX: usize = 20;
/// 붙인 그림이 놓이는 곳 (문서 폴더 안)
pub const PIC_DIR: &str = "도장그림";
/// 처리한 도장 기록이 놓이는 곳 (문서 폴더 안)
pub const LOG_DIR: &str = "도장기록";
fn pics(s: &Value) -> Vec<String> { s["그림"].as_array().map(|a| a.iter().map(sv).filter(|x| !x.is_empty()).collect()).unwrap_or_default() }
fn safe_name(n: &str) -> bool { !n.is_empty() && !n.contains(['/', '\\', ':']) && !n.starts_with('.') }
/// 붙일 칸 확인 · 자리 읽기 → (쪽, 칸, 자리)
fn spot(doc: &PasDoc, c: &Value) -> Result<(usize, String, [f64; 4]), String> {
    let k = sv(&c["칸"]);
    let r = rect4(&c["자리"]).ok_or("「자리」 [x, y, 너비, 높이] 가 필요합니다 (칸이 있으면 칸 안 비율 0~1, 없으면 쪽 위 mm)")?;
    let p = if !k.is_empty() {
        if !doc.live(&k) { return Err(format!("칸 「{}」이 없습니다", k)); }
        if r.iter().any(|v| !(0.0..=1.0).contains(v)) { return Err("칸 안 자리는 0~1 비율입니다".into()); }
        doc.page_of(&k).ok_or("칸의 쪽을 찾지 못함")?
    } else { c["쪽"].as_u64().ok_or("칸이 없으면 「쪽」(0부터)이 필요합니다")? as usize };
    if p >= doc.page_count() { return Err(format!("{}쪽이 없습니다", p)); }
    Ok((p, k, r))
}

fn list(doc: &PasDoc) -> Vec<Value> { doc.ed()["도장"].as_array().cloned().unwrap_or_default() }
fn num(v: &Value) -> Option<u64> { v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().trim_start_matches('#').parse().ok())) }
fn rect4(v: &Value) -> Option<[f64; 4]> { let a = v.as_array()?; if a.len() != 4 { return None; } Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?, a[3].as_f64()?]) }

/// 도장의 쪽 위 자리(mm) [x, y, 너비, 높이]
pub fn page_rect(doc: &PasDoc, s: &Value) -> Option<[f64; 4]> {
    let r = rect4(&s["자리"])?;
    let k = sv(&s["칸"]);
    if k.is_empty() || !doc.live(&k) { return if k.is_empty() { Some(r) } else { None }; }
    let b = doc.rect(&k);
    Some([b[0] + r[0] * b[2], b[1] + r[1] * b[3], r[2] * b[2], r[3] * b[3]])
}
/// AI에게 줄 목록 — 쪽(0부터) · 칸 · 이름표 · 쪽 위 자리 mm · 메모 · 칸 글 앞부분 · 칸 그림
pub fn listing(doc: &PasDoc) -> Vec<Value> {
    list(doc).iter().map(|s| {
        let k = sv(&s["칸"]);
        let mut o = json!({"번호": s["번호"], "쪽": s["쪽"], "메모": s["메모"], "누가": s["누가"]});
        if !k.is_empty() {
            o["칸"] = json!(k);
            o["이름표"] = json!(doc.tag(&k));
            o["칸이름"] = json!(doc.label(&k));
            o["칸종류"] = json!(doc.kind(&k));
            let t = doc.text(&k); if !t.is_empty() { o["칸글"] = json!(t.chars().take(200).collect::<String>()); }
            if let Some(i) = doc.img_of(&k) { o["칸그림"] = json!(i); }
            if !doc.live(&k) { o["알림"] = json!("이 도장이 붙은 칸이 빠졌습니다"); }
        }
        if let Some(r) = page_rect(doc, s) { o["쪽자리mm"] = json!(r.iter().map(|x| (x * 10.0).round() / 10.0).collect::<Vec<_>>()); o["점"] = json!(r[2] < 0.5 && r[3] < 0.5); }
        if !s["답"].is_null() { o["답"] = s["답"].clone(); }
        let ps = pics(s);
        if !ps.is_empty() { o["붙인그림"] = json!(ps.iter().map(|f| format!("{}/{}", PIC_DIR, f)).collect::<Vec<_>>()); }
        o
    }).collect()
}
// ───────────────────────── 읽은 도장 (지운 번호가 다시 쓰여도 다른 도장을 건드리지 않게) ─────────────────────────
// 새 도장은 「남은 가장 큰 번호 + 1」이라, AI가 읽은 뒤 그 도장을 지우고 새로 찍으면 같은 번호가 다시 나옴.
// 그래서 AI가 낸 도장 명령에는 읽을 때의 도장 id와 메모 지문을 「읽은도장」으로 적고, 지금 그 번호의 도장이 그것이 아니면 그 명령만 건너뜀.
const READ: &str = "읽은도장";
fn memo_sig(s: &Value) -> Value { json!(crate::find::hash(&sv(&s["메모"]))) }
fn no_of(v: &Value) -> String { sv(v).trim().trim_start_matches('#').to_string() }
fn aims(c: &Value) -> bool { let n = sv(&c["명령"]); n.starts_with("도장.") && n != "도장.찍기" }
/// 지금 도장들의 번호 → 읽은 표시. AI에게 도장 목록을 준 쪽이 들고 있다가 pin에 줌
pub fn seen(doc: &PasDoc) -> Map<String, Value> { list(doc).iter().map(|s| (no_of(&s["번호"]), json!({"id": sv(&s["id"]), "메모": memo_sig(s)}))).collect() }
/// 명령마다 「읽은도장」을 적음. read = 목록을 읽을 때의 것. AI가 스스로 적은 값은 버리고 다시 적음
pub fn pin(cmds: &mut Vec<Value>, read: &Map<String, Value>) {
    for c in cmds.iter_mut() { if let Some(o) = c.as_object_mut() { o.shift_remove(READ); } }
    fill(cmds, read);
}
/// 아직 안 적힌 도장 명령에만 적음. 「모두」는 읽은 도장만큼 하나씩으로 풂 (그 뒤에 찍은 도장까지 지우지 않게)
pub fn fill(cmds: &mut Vec<Value>, read: &Map<String, Value>) {
    let mut out = vec![];
    for mut c in cmds.drain(..) {
        if !aims(&c) || !c[READ].is_null() { out.push(c); continue; }
        if sv(&c["번호"]) == "모두" && !read.is_empty() {
            out.extend(read.iter().map(|(n, m)| { let mut c = c.clone(); c["번호"] = json!(n.parse::<u64>().unwrap_or(0)); c[READ] = m.clone(); c }));
            continue;
        }
        if let Some(m) = read.get(&no_of(&c["번호"])) { c[READ] = m.clone(); }
        out.push(c);
    }
    *cmds = out;
}
/// 이 도장 명령을 건너뛸 까닭 (없으면 그대로 함)
pub fn stale(doc: &PasDoc, c: &Value) -> Option<String> {
    let m = &c[READ];
    if !aims(c) || m.is_null() { return None; }
    let no = no_of(&c["번호"]);
    let l = list(doc);
    let Some(s) = l.iter().find(|s| no_of(&s["번호"]) == no) else { return Some(gone_note(&no)) };
    if sv(&s["id"]) != sv(&m["id"]) { return Some(format!("{}번은 AI가 읽은 뒤에 새로 찍은 도장이라 그대로 둠", no)); }
    if memo_sig(s) != m["메모"] { return Some(memo_note(&no)); }
    None
}
/// 새 도장의 번호: 남은 가장 큰 번호 + 1 (작가 12-25 「그대로」)
pub fn next_no(doc: &PasDoc) -> u64 { list(doc).iter().filter_map(|s| s["번호"].as_u64()).max().unwrap_or(0) + 1 }
pub fn gone_note(no: &str) -> String { format!("{}번 도장은 이미 지워져 있음", no) }
pub fn memo_note(no: &str) -> String { format!("{}번 도장은 그 사이에 메모가 바뀌어 그대로 둠", no) }

pub fn run(doc: &mut PasDoc, c: &Value, n: &str) -> Result<(Value, String), String> {
    if let Some(why) = stale(doc, c) { return Ok((json!({"건너뜀": true}), why)); }
    let mut l = list(doc);
    let find = |l: &Vec<Value>, c: &Value| -> Result<usize, String> {
        let no = num(&c["번호"]).ok_or("「번호」(도장 번호)가 필요합니다")?;
        l.iter().position(|s| s["번호"].as_u64() == Some(no)).ok_or(format!("{}번 도장이 없습니다", no))
    };
    let out = match n {
        "도장.찍기" => {
            let (p, k, r) = spot(doc, c)?;
            let no = next_no(doc);
            let mut s = json!({"번호": no, "쪽": p, "자리": r, "메모": sv(&c["메모"]), "누가": if sv(&c["누가"]).is_empty() { "작가".to_string() } else { sv(&c["누가"]) }});
            if !k.is_empty() { s["칸"] = json!(k); }
            if !sv(&c["id"]).is_empty() { s["id"] = c["id"].clone(); }
            l.push(s);
            (json!({"번호": no}), format!("{}쪽에 {}번 도장", p + 1, no))
        }
        // v2.6.19 도장 옮기기 · 그림 붙이기 (작가 12-25)
        "도장.옮기기" => {
            let i = find(&l, c)?;
            let (p, k, r) = spot(doc, c)?;
            let s = &mut l[i];
            s["쪽"] = json!(p); s["자리"] = json!(r);
            if k.is_empty() { s.as_object_mut().map(|o| o.shift_remove("칸")); } else { s["칸"] = json!(k); }
            (json!(null), format!("{}번 도장을 {}쪽으로 옮김", s["번호"], p + 1))
        }
        "도장.그림" => {
            let i = find(&l, c)?;
            let mut ps = pics(&l[i]);
            let add: Vec<String> = c["넣기"].as_array().map(|a| a.iter().map(sv).collect()).unwrap_or_default();
            let del = sv(&c["빼기"]);
            if let Some(b) = add.iter().find(|n| !safe_name(n)) { return Err(format!("그림 이름이 이상합니다: 「{}」", b)); }
            ps.retain(|x| *x != del);
            for a in add { if !ps.contains(&a) { ps.push(a); } }
            if ps.len() > PIC_MAX { return Err(format!("도장 하나에 그림은 {}장까지입니다", PIC_MAX)); }
            let n = ps.len();
            if n == 0 { l[i].as_object_mut().map(|o| o.shift_remove("그림")); } else { l[i]["그림"] = json!(ps); }
            (json!(n), format!("{}번 도장에 그림 {}장", l[i]["번호"], n))
        }
        "도장.메모" => { let i = find(&l, c)?; l[i]["메모"] = json!(sv(&c["메모"])); (json!(null), format!("{}번 도장 메모", l[i]["번호"])) }
        "도장.답" => { let i = find(&l, c)?; l[i]["답"] = json!(sv(&c["답"])); (json!(null), format!("{}번 도장에 답", l[i]["번호"])) }
        "도장.지움" => {
            if sv(&c["번호"]) == "모두" { let n = l.len(); l.clear(); (json!(n), format!("도장 {}개 모두 지움", n)) }
            else { let i = find(&l, c)?; let s = l.remove(i); (json!(null), format!("{}번 도장 지움", s["번호"])) }
        }
        _ => return Err(format!("모르는 명령입니다: 「{}」", n)),
    };
    if l.is_empty() { doc.v["편집"].as_object_mut().map(|o| o.shift_remove("도장")); } else { doc.v["편집"]["도장"] = json!(l); }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stamp_cycle() {
        let real = "tests/local/sample.pas.json";
        if !std::path::Path::new(real).exists() { eprintln!("실제 파일 없음 — 건너뜀"); return; }
        let mut d = crate::doc::load_str(&std::fs::read_to_string(real).unwrap(), "20261221-040000").unwrap().doc;
        let k = d.page_keys(0)[0].clone();
        let r = crate::cmd::apply(&mut d, &json!({"명령": "도장.찍기", "칸": k, "자리": [0.5, 0.5, 0.0, 0.0], "메모": "표로 다시"}), "화면", "t").unwrap();
        let _ = r;
        crate::cmd::apply(&mut d, &json!({"명령": "도장.찍기", "쪽": 0, "자리": [10.0, 10.0, 20.0, 5.0], "메모": "빈 곳"}), "화면", "t").unwrap();
        let l = listing(&d);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0]["번호"], json!(1)); assert_eq!(l[0]["메모"], json!("표로 다시")); assert_eq!(l[0]["점"], json!(true));
        assert_eq!(l[1]["쪽자리mm"], json!([10.0, 10.0, 20.0, 5.0]));
        crate::cmd::apply(&mut d, &json!({"명령": "도장.답", "번호": 2, "답": "네"}), "AI", "t").unwrap();
        crate::cmd::apply(&mut d, &json!({"명령": "도장.지움", "번호": 1}), "AI", "t").unwrap();
        let l = listing(&d);
        assert_eq!(l.len(), 1); assert_eq!(l[0]["답"], json!("네"));
        assert!(crate::cmd::apply(&mut d, &json!({"명령": "도장.지움", "번호": 9}), "AI", "t").is_err());
        crate::cmd::apply(&mut d, &json!({"명령": "도장.지움", "번호": "모두"}), "AI", "t").unwrap();
        assert!(d.ed().get("도장").is_none());
    }
    #[test]
    fn stamp_move_and_pics() {
        let mut d = PasDoc { v: json!({"PAS문서": "PAS", "판번호": 1, "배치표": {"쪽": [{"블록": []}, {"블록": []}]}, "편집": {"도장": [{"번호": 3, "쪽": 0, "칸": "0_0", "자리": [0.1, 0.1, 0.0, 0.0], "메모": "m", "답": "네"}]}, "통합정보": {}, "기록": []}) };
        run(&mut d, &json!({"번호": 3, "쪽": 1, "자리": [5.0, 6.0, 7.0, 8.0]}), "도장.옮기기").unwrap();
        let s = d.ed()["도장"][0].clone();
        assert_eq!(s, json!({"번호": 3, "쪽": 1, "자리": [5.0, 6.0, 7.0, 8.0], "메모": "m", "답": "네"}));
        assert!(run(&mut d, &json!({"번호": 3, "쪽": 9, "자리": [0, 0, 0, 0]}), "도장.옮기기").is_err());
        let many: Vec<String> = (0..20).map(|i| format!("a{}.png", i)).collect();
        run(&mut d, &json!({"번호": 3, "넣기": many}), "도장.그림").unwrap();
        assert!(run(&mut d, &json!({"번호": 3, "넣기": ["x.png"]}), "도장.그림").is_err());
        assert!(run(&mut d, &json!({"번호": 3, "넣기": ["../x.png"]}), "도장.그림").is_err());
        run(&mut d, &json!({"번호": 3, "빼기": "a0.png"}), "도장.그림").unwrap();
        assert_eq!(listing(&d)[0]["붙인그림"].as_array().unwrap().len(), 19);
    }
}
