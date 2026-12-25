//! 칸 찾기 (v2.6.22) — 이름표로 찾기 · 제안의 「칸표」(노린 칸의 지문)로 지금 문서에서 같은 칸을 다시 찾기
//!
//! 저장본을 다시 읽으면 뺀 칸이 없어지고 번호가 당겨져, AI가 아는 「7_6」이 화면에서는 「7_7」일 수 있다.
//! 그래서 제안에는 명령과 함께 노린 칸이 어떤 칸이었는지(이름표 · 이름 · 종류 · 자리 · 글)를 적고,
//! 받을 때 그것으로 찾는다. 하나로 정해지지 않으면 고르지 않고 멈춘다.
//!   칸표   = {"7_6": {칸, 쪽, 쪽이름, 이름표, 종류, 이름, 자리, 글, 내용}}
//!   쪽표   = {"3": {이름, 구역}}   도장표 = {"38": 메모 앞부분}   그림표 = {"3_1": {파일, 쪽, 자르기}}
use crate::doc::PasDoc;
use crate::util::*;
use serde_json::{json, Map, Value};

/// 이름표 → 칸 이름. 여러 칸이 같은 이름표를 쓰면 「쪽」으로 좁히고, 그래도 여럿이면 고르지 않고 알림
pub fn by_tag(doc: &PasDoc, t: &str, page: Option<usize>) -> Result<Option<String>, String> {
    let mut ks: Vec<String> = doc.ed()["tag"].as_object().map(|o| o.iter().filter(|(k, v)| v.as_str() == Some(t) && doc.live(k)).map(|(k, _)| k.clone()).collect()).unwrap_or_default();
    if ks.len() > 1 && page.is_some() {
        let here: Vec<String> = ks.iter().filter(|k| doc.page_of(k) == page).cloned().collect();
        if !here.is_empty() { ks = here; }
    }
    if ks.len() > 1 {
        ks.sort_by_key(|k| (doc.page_of(k), k.clone()));
        let l: Vec<String> = ks.iter().take(8).map(|k| format!("{}({}페이지)", k, doc.page_of(k).unwrap_or(0) + 1)).collect();
        return Err(format!("이름표 「{}」을(를) {}칸이 함께 씁니다: {}{} — 칸 이름으로 주세요", t, ks.len(), l.join(" · "), if ks.len() > 8 { " …" } else { "" }));
    }
    Ok(ks.pop())
}
/// 명령의 「칸」 값 → 칸 이름
pub fn kan(doc: &PasDoc, x: &str, page: Option<usize>) -> Result<String, String> {
    if x.is_empty() || doc.exists(x) { return Ok(x.to_string()); }
    by_tag(doc, x, page)?.ok_or(format!("칸 「{}」을(를) 찾지 못함 — 칸 이름(예 \"3_2\")이나 이름표를 주세요 (이름표 목록: get_page의 칸마다 「이름표」)", x))
}
/// 명령의 「쪽」 (수 · 숫자 글 · "p3" 모두)
pub fn page_num(v: &Value) -> Option<usize> {
    v.as_u64().map(|x| x as usize)
        .or_else(|| v.as_f64().filter(|f| *f >= 0.0 && f.fract() == 0.0 && *f < 1e6).map(|f| f as usize))
        .or_else(|| v.as_str().and_then(|s| s.trim().trim_start_matches('p').parse().ok()))
}

// ───────────────────────── 지문 ─────────────────────────
pub(crate) fn hash(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
    format!("{:016x}", h)
}
/// 자료 안에서 사람이 읽는 글만 (표 셀 · 조각 글 · 도형 글) — 그림 번호나 수 모양이 달라져도 같은 자료면 같게
fn words(d: &Value, out: &mut String) {
    match d {
        Value::Array(a) => for x in a { words(x, out); },
        Value::Object(o) => for (k, x) in o {
            match (k.as_str(), x) {
                ("표" | "칸" | "항목", _) => cells(x, out),
                ("text" | "글" | "label" | "t", Value::String(s)) => { out.push_str(s); out.push('\u{1}'); }
                ("svg", Value::String(s)) if !s.starts_with('@') => svg_words(s, out),
                _ => {}
            }
        },
        _ => {}
    }
}
fn cells(d: &Value, out: &mut String) {
    match d {
        Value::Array(a) => for x in a { cells(x, out); },
        Value::Object(_) => words(d, out),
        Value::Null => out.push('\u{1}'),
        x => { out.push_str(&sv(x)); out.push('\u{1}'); }
    }
}
fn svg_words(s: &str, out: &mut String) {
    let mut tag = false;
    let mut t = String::new();
    for c in s.chars() {
        if c == '<' { if !t.trim().is_empty() { out.push_str(t.trim()); out.push('\u{1}'); } t.clear(); tag = true; } else if c == '>' { tag = false; } else if !tag { t.push(c); }
    }
}
fn squeeze(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") }
fn head(s: &str, n: usize) -> String { s.chars().take(n).collect() }

/// 칸 하나의 지문
pub fn mark(doc: &PasDoc, k: &str) -> Value {
    let t = squeeze(&doc.text(k));
    let mut w = String::new();
    words(&doc.ed()["dat"][k], &mut w);
    let p = doc.page_of(k);
    json!({"칸": k, "쪽": p, "쪽이름": p.map(|p| sv(&doc.plan()["쪽"][p]["이름"])), "이름표": doc.tag(k), "종류": doc.kind(k), "이름": doc.label(k),
        "자리": doc.rect(k).iter().map(|x| (x * 10.0).round() / 10.0).collect::<Vec<_>>(), "글": head(&t, 40), "내용": hash(&format!("{}\u{2}{}", t, squeeze(&w)))})
}
/// 살아 있는 모든 칸의 지문 (제안 하나를 맞출 때 한 번만 만듦)
pub fn all_marks(doc: &PasDoc) -> Vec<Value> { (0..doc.page_count()).flat_map(|p| doc.page_keys(p)).map(|k| mark(doc, &k)).collect() }
fn near(a: &Value, b: &Value) -> bool { (0..4).all(|i| (fv(&a["자리"][i]) - fv(&b["자리"][i])).abs() <= 0.5) }

/// 지문으로 지금 문서의 칸 찾기 → (칸 이름, 그 사이 내용이 바뀌었는지)
pub fn locate(all: &[Value], m: &Value) -> Result<(String, bool), String> {
    let name = { let t = sv(&m["이름표"]); if t.is_empty() { sv(&m["이름"]) } else { t } };
    let page = m["쪽"].as_u64().map(|p| format!("{}페이지 ", p + 1)).unwrap_or_default();
    let same: Vec<&Value> = all.iter().filter(|x| ["쪽이름", "이름표", "종류", "이름"].iter().all(|f| x[*f] == m[*f])).collect();
    let hit = |x: &Value| Ok((sv(&x["칸"]), x["내용"] != m["내용"]));
    // 차례로: 자리와 내용이 모두 같음 → 내용만 같음 → 자리만 같음 → 이름 · 이름표가 같은 것이 하나뿐
    let steps: [(bool, bool); 4] = [(true, true), (false, true), (true, false), (false, false)];
    for (pos, body) in steps {
        let l: Vec<&&Value> = same.iter().filter(|x| (!pos || near(x, m)) && (!body || x["내용"] == m["내용"])).collect();
        match l.as_slice() {
            [] => continue,
            [x] => return hit(x),
            // 한자리에 겹쳐 놓인 똑같은 칸은 번호까지 같을 때만
            many => return match many.iter().find(|x| pos && body && x["칸"] == m["칸"]) { Some(x) => hit(x), None => Err(format!("{}「{}」 칸과 비슷한 칸이 {}개라 어느 칸인지 알 수 없습니다", page, name, many.len())) },
        }
    }
    Err(format!("{}「{}」 칸을 지금 문서에서 찾지 못했습니다", page, name))
}

/// 문서 지문 — 같은 문서에서 갈라진 저장본인지 (페이지 이름 차례)
pub fn doc_sig(doc: &PasDoc) -> String {
    hash(&doc.plan()["쪽"].as_array().map(|a| a.iter().map(|p| format!("{}|{}", sv(&p["구역"]), sv(&p["이름"]))).collect::<Vec<_>>().join("\n")).unwrap_or_default())
}
/// 저장할 때마다 붙는 시각 꼬리를 뗀 문서 이름
pub fn doc_stem(n: &str) -> String {
    let n = n.trim().rsplit(['/', '\\']).next().unwrap_or(""); let n = crate::docname::stem(n);
    if let Some((a, t)) = n.rsplit_once('_') { if (t.len() == 15 || t.len() == 13) && t.contains('-') && t.chars().all(|c| c.is_ascii_digit() || c == '-') { return a.to_string(); } }
    n.to_string()
}
/// 이 제안이 다른 문서의 것인가. 이름이 달라도 페이지 구성이 같으면 같은 문서로 봄(이름만 바꿔 저장한 것)
pub fn other_doc(doc: &PasDoc, now_name: &str, prop: &Value) -> bool {
    let n = sv(&prop["문서"]);
    if n.is_empty() || now_name.is_empty() || doc_stem(&n) == doc_stem(now_name) { return false; }
    sv(&prop["문서지문"]) != doc_sig(doc)
}

// ───────────────────────── 제안에 적기 ─────────────────────────
fn srcs(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(o) => for (k, x) in o { match x { Value::String(s) if k == "src" => out.push(s.clone()), _ => srcs(x, out) } },
        Value::Array(a) => for x in a { srcs(x, out); },
        _ => {}
    }
}
fn swap_srcs(v: &mut Value, m: &Map<String, Value>) {
    match v {
        Value::Object(o) => for (k, x) in o.iter_mut() {
            let to = if k == "src" { x.as_str().and_then(|s| m.get(s)).cloned() } else { None };
            match to { Some(n) => *x = n, None => swap_srcs(x, m) }
        },
        Value::Array(a) => for x in a.iter_mut() { swap_srcs(x, m); },
        _ => {}
    }
}
fn pic_mark(sp: &Value) -> Value { json!({"파일": sp["파일"], "쪽": sp["쪽"], "자르기": sp["자르기"]}) }
fn stamp_no(v: &Value) -> String { sv(v).trim().trim_start_matches('#').to_string() }
/// 명령 목록에 곁들일 표들 (doc = AI가 읽은 문서). 한 제안 안에서 묶음을 지우면 뒤 번호가 모두 달라지므로 그 뒤 칸 명령은 막음
pub fn marks(doc: &PasDoc, cmds: &[Value]) -> Result<Value, String> {
    // 페이지 차례는 문서지문이 같을 때만 받으므로 칸 · 쪽 지문이 필요 없음
    if crate::pgcmd::only(cmds)? { return Ok(json!({"칸표": {}, "문서지문": doc_sig(doc)})); }
    let (mut ks, mut ps, mut st, mut im) = (Map::new(), Map::new(), Map::new(), Map::new());
    let stamps = doc.ed()["도장"].as_array().cloned().unwrap_or_default();
    let mut gone = false;
    for c in cmds {
        let n = sv(&c["명령"]);
        if gone && (c["칸"].is_string() || !c["쪽"].is_null()) { return Err("「묶음.삭제」 뒤에는 페이지 번호가 달라져 칸 · 쪽을 고칠 수 없습니다 — 「묶음.삭제」를 맨 끝에 두세요".into()); }
        gone |= n == "묶음.삭제";
        if let Some(x) = c["칸"].as_str().filter(|x| !x.is_empty()) { if let Ok(k) = kan(doc, x, page_num(&c["쪽"])) { if doc.live(&k) { ks.insert(x.into(), mark(doc, &k)); } } }
        if let Some(p) = page_num(&c["쪽"]) { if let Some(pg) = doc.plan()["쪽"].get(p) { ps.insert(p.to_string(), json!({"이름": pg["이름"], "구역": pg["구역"]})); } }
        if n.starts_with("도장.") { for s in &stamps { if stamp_no(&s["번호"]) == stamp_no(&c["번호"]) { st.insert(stamp_no(&s["번호"]), json!(head(&sv(&s["메모"]), 60))); } } }
        let mut l = vec![];
        if let Some(s) = c["그림"].as_str() { l.push(s.to_string()); }
        srcs(&c["자료"], &mut l);
        for s in l { if let Some(sp) = doc.img_spec(&s) { im.insert(s, pic_mark(&sp)); } }
    }
    let mut o = json!({"칸표": ks, "문서지문": doc_sig(doc)});
    for (k, m) in [("쪽표", ps), ("도장표", st), ("그림표", im)] { if !m.is_empty() { o[k] = Value::Object(m); } }
    Ok(o)
}

// ───────────────────────── 받을 때 맞추기 ─────────────────────────
/// 글이나 자료를 덮거나 칸을 없애는 명령 — 그 사이 작가가 내용을 고쳤으면 받지 않음
fn overwrites(n: &str) -> bool { matches!(n, "칸.글" | "칸.서식글" | "칸.자료" | "칸.프리셋" | "칸.나눔" | "칸.빼기" | "도형.글") || n.starts_with("표.") }
/// 예전에 만든 제안(칸표 없음)이라 그때 그 칸인지 확인할 수 없음
pub fn unsure(prop: &Value, cmds: &[Value]) -> bool { !prop["칸표"].is_object() && cmds.iter().any(|c| c["칸"].as_str().map(|x| !x.is_empty()).unwrap_or(false)) }
/// 제안의 명령을 지금 문서의 칸 이름 · 쪽 · 그림 번호로 바꿈. imgs = (그림 번호, 그림 지정). 돌려줌: (명령들, 알릴 말들)
pub fn rebind(doc: &PasDoc, prop: &Value, cmds: &[Value], imgs: &[(String, Value)]) -> Result<(Vec<Value>, Vec<String>), String> {
    let has = prop["칸표"].is_object();
    let mut notes = vec![];
    let (mut map, mut pics, mut pages): (Map<String, Value>, Map<String, Value>, Map<String, Value>) = Default::default();
    let mut changed = vec![];
    if let Some(o) = prop["칸표"].as_object().filter(|o| !o.is_empty()) {
        let all = all_marks(doc);
        for (x, m) in o { let (k, ch) = locate(&all, m)?; if ch { changed.push(x.clone()); } map.insert(x.clone(), json!(k)); }
    }
    for (p, m) in prop["쪽표"].as_object().into_iter().flatten() {
        let same = |pg: &Value| pg["이름"] == m["이름"] && pg["구역"] == m["구역"];
        let l: Vec<usize> = doc.plan()["쪽"].as_array().map(|a| a.iter().enumerate().filter(|x| same(x.1)).map(|x| x.0).collect()).unwrap_or_default();
        let here = p.parse::<usize>().unwrap_or(usize::MAX);
        let to = if l.contains(&here) { here } else if l.len() == 1 { l[0] } else { return Err(format!("「{}」 페이지를 지금 문서에서 찾지 못했습니다", sv(&m["이름"]))) };
        pages.insert(p.clone(), json!(to));
    }
    for (s, m) in prop["그림표"].as_object().into_iter().flatten() {
        if imgs.iter().any(|(id, sp)| id == s && pic_mark(sp) == *m) { continue; }
        let hit = imgs.iter().find(|x| pic_mark(&x.1) == *m).or_else(|| imgs.iter().find(|x| !m["파일"].is_null() && x.1["파일"] == m["파일"]));
        match hit { Some((id, _)) => { pics.insert(s.clone(), json!(id)); } None => return Err(format!("그림 「{}」을(를) 이 문서에서 찾지 못했습니다", sv(&m["파일"]))) }
    }
    let stamps = doc.ed()["도장"].as_array().cloned().unwrap_or_default();
    let note = |l: &mut Vec<String>, m: String| if !l.contains(&m) { l.push(m) };
    let mut drawn = false; // 이 제안 안에서 새로 찍은 도장이 있음
    let mut out = vec![];
    for c in cmds {
        let mut c = c.clone();
        let n = sv(&c["명령"]);
        if let Some(x) = c["칸"].as_str().map(|s| s.to_string()).filter(|x| !x.is_empty()) {
            if changed.contains(&x) && overwrites(&n) { return Err(format!("「{}」 칸의 내용이 그 사이에 바뀌었습니다 — 지금 문서로 제안을 다시 만들어야 합니다", { let t = sv(&prop["칸표"][&x]["이름표"]); if t.is_empty() { x.clone() } else { t } })); }
            match map.get(&x) {
                Some(k) => c["칸"] = k.clone(),
                // 칸표에 없는 배치표 칸 번호: 어느 칸인지 알 수 없음
                None if has && is_orig(&x) => return Err(format!("칸 「{}」을(를) 찾지 못했습니다", x)),
                None => if !has { old_key(doc, &x)?; },
            }
        }
        if let Some(p) = page_num(&c["쪽"]) { if let Some(q) = pages.get(&p.to_string()) { c["쪽"] = q.clone(); } }
        if let Some(id) = c["그림"].as_str().and_then(|s| pics.get(s)).cloned() { c["그림"] = id; }
        if let Some(d) = c.get_mut("자료") { swap_srcs(d, &pics); }
        if n.starts_with("도장.") && n != "도장.찍기" && sv(&c["번호"]) != "모두" {
            let no = stamp_no(&c["번호"]);
            // 도장 하나가 달라졌다고 나머지 고침까지 막지 않음 — 그 도장 명령만 빼고 알림
            if let Some(why) = crate::stamp::stale(doc, &c) { note(&mut notes, why); continue; }
            if c["읽은도장"].is_null() { match (stamps.iter().find(|s| stamp_no(&s["번호"]) == no), prop["도장표"][&no].as_str()) {
                (None, _) if !drawn => { note(&mut notes, crate::stamp::gone_note(&no)); continue; }
                (Some(s), Some(m)) if head(&sv(&s["메모"]), 60) != m => { note(&mut notes, crate::stamp::memo_note(&no)); continue; }
                _ => {}
            } }
        }
        drawn |= n == "도장.찍기";
        out.push(c);
    }
    let moved = map.iter().filter(|(a, b)| is_orig(a) && Some(a.as_str()) != b.as_str()).count();
    if moved > 0 { notes.push(format!("번호가 바뀐 칸 {}개는 이름과 자리로 다시 찾음", moved)); }
    Ok((out, notes))
}
/// 칸표가 없는 예전 제안: 그 페이지에서 앞 칸을 뺐으면 번호가 밀렸을 수 있어 받지 않음
fn old_key(doc: &PasDoc, x: &str) -> Result<(), String> {
    let Some((p, b)) = split_key(x) else { return Ok(()) };
    if (0..=b).any(|i| doc.deleted(&format!("{}_{}", p, i))) { return Err(format!("예전에 만든 제안인데 {}페이지에서 칸을 뺀 적이 있어 어느 칸인지 알 수 없습니다 — 지금 문서로 다시 만들어야 합니다", p + 1)); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmd::apply;
    fn plan() -> Value {
        let b = |l: &str, t: &str, r: i64| json!({"k": "txt", "label": l, "text": t, "c": 0, "n": 4, "r": r, "m": 2, "이름표": l});
        json!({"쪽": [{"이름": "표지", "구역": "C", "블록": [b("제목", "가", 0)]}, {"이름": "구조", "구역": "P01", "블록": [b("제목", "나", 0), b("설명", "다", 2), b("보", "라", 4)]}]})
    }
    fn doc(p: Value) -> PasDoc { crate::doc::load_value(p, "t").unwrap().doc }
    #[test]
    fn same_tag_is_not_guessed() {
        let mut d = doc(plan());
        let e = apply(&mut d, &json!({"명령": "칸.글", "칸": "제목", "글": "x"}), "Claude", "t").unwrap_err();
        assert!(e.contains("2칸") && e.contains("1_0(2페이지)"), "{}", e);
        apply(&mut d, &json!({"명령": "칸.글", "칸": "제목", "쪽": 1, "글": "x"}), "Claude", "t").unwrap();
        assert_eq!((d.text("1_0"), d.text("0_0")), ("x".into(), "가".into()));
    }
    /// 화면에서는 칸을 뺐고(1_0), AI는 번호가 당겨진 저장본을 읽음
    #[test]
    fn finds_kan_after_renumber() {
        let mut screen = doc(plan());
        let mut p2 = plan();
        p2["쪽"][1]["블록"].as_array_mut().unwrap().remove(0);
        let saved = doc(p2);
        apply(&mut screen, &json!({"명령": "칸.빼기", "칸": "1_0"}), "화면", "t").unwrap();
        let text = [json!({"명령": "칸.글", "칸": "1_1", "글": "새 글"})]; // 저장본의 1_1 = 「보」
        let look = [json!({"명령": "칸.꾸밈", "칸": "1_1", "값": {"fs": 9}})];
        let p = marks(&saved, &text).unwrap();
        let (out, notes) = rebind(&screen, &p, &text, &[]).unwrap();
        assert_eq!((out[0]["칸"].as_str(), notes.len()), (Some("1_2"), 1));
        assert!(rebind(&screen, &json!({}), &text, &[]).is_err()); // 예전 제안
        // 그 사이 작가가 글을 고쳤으면: 글을 덮는 것은 막고 꾸밈은 됨
        apply(&mut screen, &json!({"명령": "칸.글", "칸": "1_2", "글": "작가 글"}), "화면", "t").unwrap();
        assert!(rebind(&screen, &p, &text, &[]).is_err());
        assert_eq!(rebind(&screen, &p, &look, &[]).unwrap().0[0]["칸"], "1_2");
        // 노린 칸을 뺐으면 다른 칸으로 옮겨 가지 않음
        apply(&mut screen, &json!({"명령": "칸.빼기", "칸": "1_2"}), "화면", "t").unwrap();
        assert!(rebind(&screen, &p, &look, &[]).is_err());
    }
    #[test]
    fn page_moves_with_name() {
        let saved = { let mut p = plan(); p["쪽"].as_array_mut().unwrap().remove(0); doc(p) };
        let c = [json!({"명령": "쪽.머리", "쪽": 0, "값": {"글": "x"}})];
        assert_eq!(rebind(&doc(plan()), &marks(&saved, &c).unwrap(), &c, &[]).unwrap().0[0]["쪽"], 1);
        assert!(marks(&saved, &[json!({"명령": "묶음.삭제", "묶음": "x"}), c[0].clone()]).is_err());
    }
    #[test]
    fn other_document() {
        let d = doc(plan());
        assert!(!other_doc(&d, "가_20261225-130000.pas.json", &json!({"문서": "가_20261224-120000.pas.json"})));
        assert!(!other_doc(&d, "나", &json!({"문서": "가.pas.json", "문서지문": doc_sig(&d)})));
        assert!(other_doc(&d, "나", &json!({"문서": "가.pas.json"})));
    }
    #[test]
    fn stamp_gone_is_skipped() {
        let (o, n) = rebind(&doc(plan()), &json!({"칸표": {}}), &[json!({"명령": "도장.지움", "번호": 3})], &[]).unwrap();
        assert!(o.is_empty() && n.len() == 1);
    }
    fn stamped(l: Value) -> PasDoc { let mut d = doc(plan()); d.v["편집"]["도장"] = l; d }
    fn st(no: u64, id: &str, memo: &str) -> Value { json!({"번호": no, "id": id, "쪽": 0, "자리": [1.0, 1.0, 0.0, 0.0], "메모": memo, "누가": "작가"}) }
    fn work() -> Vec<Value> { vec![json!({"명령": "칸.글", "칸": "1_1", "글": "고침"}), json!({"명령": "도장.답", "번호": 2, "답": "했습니다"}), json!({"명령": "도장.지움", "번호": 2})] }
    fn names(l: &[Value]) -> Vec<String> { l.iter().map(|c| sv(&c["명령"])).collect() }
    /// AI가 읽은 뒤 2번을 지우고 새로 찍어 번호 2가 다시 쓰임 → 새 도장은 그대로, 나머지는 받음
    #[test]
    fn reused_number_is_another_stamp() {
        use crate::stamp::{fill, pin, seen};
        let read = stamped(json!([st(1, "a", "하나"), st(2, "b", "키워 줘")]));
        for memo in ["키워 줘", "줄여 줘"] {
            let mut now = stamped(json!([st(1, "a", "하나"), st(2, "c", memo)]));
            assert_eq!(crate::stamp::next_no(&stamped(json!([st(1, "a", "하나")]))), 2); // 번호 규칙은 그대로
            // 답하기 전에 이미 바뀌었어도(제안을 만들 때의 문서 = now) 읽을 때의 도장으로 봄
            for at in [&read, &now] {
                let mut c = work(); pin(&mut c, &seen(&read)); fill(&mut c, &seen(at));
                let (out, notes) = rebind(&now, &marks(at, &c).unwrap(), &c, &[]).unwrap();
                assert_eq!((names(&out), notes.len()), (vec!["칸.글".to_string()], 1), "{} {:?}", memo, notes);
            }
            // 바로 고치는 길(명령줄 · 화면에 바로)도 같음
            let mut c = work(); pin(&mut c, &seen(&read));
            crate::cmd::apply_all(&mut now, &Value::Array(c), "Claude", "t").unwrap();
            assert_eq!((now.text("1_1"), now.ed()["도장"].clone()), ("고침".into(), json!([st(1, "a", "하나"), st(2, "c", memo)])));
        }
        // 그대로 있는 도장은 답이 달리고 지워짐
        let mut c = work(); pin(&mut c, &seen(&read));
        let (out, notes) = rebind(&read, &marks(&read, &c).unwrap(), &c, &[]).unwrap();
        assert_eq!((out.len(), notes.len()), (3, 0));
        let mut d = read.clone(); crate::cmd::apply_all(&mut d, &Value::Array(out), "Claude", "t").unwrap();
        assert_eq!(d.ed()["도장"].as_array().unwrap().len(), 1);
    }
    /// 메모를 고쳤거나 도장을 지웠어도, 예전 제안(읽은도장 없음)이어도 나머지는 받음
    #[test]
    fn stamp_change_does_not_block_the_rest() {
        use crate::stamp::{pin, seen};
        let read = stamped(json!([st(2, "b", "키워 줘")]));
        for now in [stamped(json!([st(2, "b", "키우고 굵게")])), doc(plan())] {
            for pinned in [true, false] {
                let mut c = work(); if pinned { pin(&mut c, &seen(&read)); }
                let (out, notes) = rebind(&now, &marks(&read, &c).unwrap(), &c, &[]).unwrap();
                assert_eq!((names(&out), notes.len()), (vec!["칸.글".to_string()], 1), "{:?}", notes);
            }
        }
    }
    /// 「모두」는 읽은 도장만 · AI가 스스로 적은 표시는 버림
    #[test]
    fn all_means_what_was_read() {
        use crate::stamp::{pin, seen};
        let read = stamped(json!([st(1, "a", "하나"), st(2, "b", "둘")]));
        let mut now = stamped(json!([st(1, "a", "하나"), st(2, "b", "둘"), st(3, "c", "셋")]));
        let mut c = vec![json!({"명령": "도장.지움", "번호": "모두"})]; pin(&mut c, &seen(&read));
        crate::cmd::apply_all(&mut now, &Value::Array(c), "Claude", "t").unwrap();
        assert_eq!(now.ed()["도장"], json!([st(3, "c", "셋")]));
        let mut c = vec![json!({"명령": "도장.지움", "번호": "#2", "읽은도장": {"id": "x"}})]; pin(&mut c, &seen(&read));
        assert_eq!(c[0]["읽은도장"]["id"], "b");
    }
}
