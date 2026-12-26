//! 도장 메모가 가리키는 곳 — 「1 참고해서」 「16번처럼」 「14,15 칸에」 「위쪽에 수정한 내용 참고해서」
//! (작가의 말 「내가 도장 1찍고 다른거를 2 찍어서 1 참고해서 2도 작업해주겠어?」)
//! 도장 목록을 AI에게 줄 때 가리킨 곳의 모습과 작가가 고친 과정을 「참고」로 붙임. 저장하는 값은 없음
use crate::doc::PasDoc;
use crate::trace;
use crate::util::sv;
use serde_json::{json, Value};

/// 도장 하나에 붙이는 참고 수 · 참고 하나의 글자 수
pub const MAX: usize = 3;
pub const CHARS: usize = 900;
const LIKE: [&str; 11] = ["참고", "처럼", "같이", "대로", "따라", "맞춰", "맞추", "동일", "똑같", "비슷", "같은"];
const DIRS: [(&str, u8); 13] = [("위쪽", 0), ("윗쪽", 0), ("위 칸", 0), ("윗칸", 0), ("아래쪽", 1), ("아래 칸", 1), ("아랫칸", 1), ("왼쪽", 2), ("좌측", 2), ("오른쪽", 3), ("우측", 3), ("옆", 4), ("바로 위", 0)];

#[derive(Debug, PartialEq, Clone)]
pub struct Ref { pub say: String, pub stamp: Option<u64>, pub kan: String, pub guess: bool }

fn stamps(doc: &PasDoc) -> &[Value] { doc.ed()["도장"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) }
/// 메모에서 도장 번호를 가리킨 자리들: (번호, 그 말)
fn numbers(memo: &str) -> Vec<(u64, String)> {
    let c: Vec<char> = memo.chars().collect();
    let word = |i: usize, w: &str| w.chars().enumerate().all(|(j, x)| c.get(i + j) == Some(&x));
    let mut out = vec![]; let mut i = 0;
    while i < c.len() {
        if !c[i].is_ascii_digit() || (i > 0 && (c[i - 1].is_ascii_alphanumeric() || matches!(c[i - 1], '.' | ':' | '/' | '-'))) { i += 1; continue; }
        // 「14,15」처럼 이어 적은 번호까지. 「30,000」은 한 수라 건너뜀
        let start = i; let mut l: Vec<String> = vec![String::new()];
        while i < c.len() { if c[i].is_ascii_digit() { l.last_mut().unwrap().push(c[i]); i += 1; } else { let mut j = i; while c.get(j) == Some(&' ') { j += 1; } if matches!(c.get(j), Some(',' | '·' | '，')) { j += 1; while c.get(j) == Some(&' ') { j += 1; } if c.get(j).map(|x| x.is_ascii_digit()).unwrap_or(false) { l.push(String::new()); i = j; continue; } } break; } }
        if l.iter().skip(1).any(|x| x.len() >= 3) || l.iter().any(|x| x.len() > 3) { continue; }
        let mut j = i; while c.get(j) == Some(&' ') { j += 1; }
        let before: String = c[start.saturating_sub(4)..start].iter().collect();
        let named = before.trim_end().ends_with("도장") || before.ends_with('#');
        let ban = word(j, "번") && !["번째", "번 더", "번 반복", "번만 "].iter().any(|w| word(j, w));
        let many = l.len() > 1 && (word(j, "칸") || word(i, "에"));
        let like = LIKE.iter().any(|w| word(j, w)) || word(j, "을 참고") || word(j, "를 참고");
        if named || ban || many || like {
            let end = (j + 8).min(c.len());
            let s: String = c[start..end].iter().collect();
            for n in l { if let Ok(n) = n.parse() { if !out.iter().any(|x: &(u64, String)| x.0 == n) { out.push((n, s.trim().to_string())); } } }
        }
    }
    out
}
fn near(doc: &PasDoc, k: &str, dir: u8) -> Option<String> {
    let me = doc.rect(k);
    let p = doc.page_of(k)?;
    let (cx, cy) = (me[0] + me[2] / 2.0, me[1] + me[3] / 2.0);
    let mut best: Option<(f64, String)> = None;
    for o in doc.page_keys(p).into_iter().filter(|o| o != k) {
        let r = doc.rect(&o);
        let ox = (me[0] + me[2]).min(r[0] + r[2]) - me[0].max(r[0]); let oy = (me[1] + me[3]).min(r[1] + r[3]) - me[1].max(r[1]);
        let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let (gap, side) = match dir { 0 => (me[1] - (r[1] + r[3]), ox), 1 => (r[1] - (me[1] + me[3]), ox), 2 => (me[0] - (r[0] + r[2]), oy), 3 => (r[0] - (me[0] + me[2]), oy), _ => ((me[0] - (r[0] + r[2])).max(r[0] - (me[0] + me[2])), oy) };
        if gap < -1.0 || side <= 0.5 { continue; } // 그쪽에 나란히 있는 것만
        let d = gap.max(0.0) * 10.0 + (x - cx).hypot(y - cy);
        if best.as_ref().map(|b| d < b.0).unwrap_or(true) { best = Some((d, o)); }
    }
    best.map(|b| b.1)
}
/// 도장 하나의 메모가 가리키는 곳들
pub fn refs(doc: &PasDoc, st: &Value) -> Vec<Ref> {
    let memo = sv(&st["메모"]);
    let (me, own) = (st["번호"].as_u64(), sv(&st["칸"]));
    let mut out: Vec<Ref> = vec![];
    let mut put = |r: Ref| if !out.iter().any(|x| x.kan == r.kan && x.stamp == r.stamp) { out.push(r); };
    for (n, say) in numbers(&memo) {
        if Some(n) == me && !say.contains("참고") { continue; }
        if let Some(s) = stamps(doc).iter().find(|s| s["번호"].as_u64() == Some(n)) { let k = sv(&s["칸"]); put(Ref { say, stamp: Some(n), kan: if doc.live(&k) { k } else { String::new() }, guess: false }); }
    }
    // 이름표나 칸 이름을 「」 · 따옴표로 적은 것
    let mut rest = memo.as_str();
    while let Some(i) = rest.find(['「', '“', '"', '\'', '‘']) {
        let q = rest[i..].chars().next().unwrap_or('"'); let t = &rest[i + q.len_utf8()..];
        let Some(j) = t.find(match q { '「' => '」', '“' => '”', '‘' => '’', x => x }) else { break };
        let name = t[..j].trim();
        if !name.is_empty() && name.chars().count() <= 40 {
            let hit = doc.find_tag(name).or_else(|| { let mut v: Vec<String> = (0..doc.page_count()).flat_map(|p| doc.page_keys(p)).filter(|k| doc.label(k).trim() == name).collect(); if v.len() == 1 { v.pop() } else { None } });
            if let Some(k) = hit.filter(|k| doc.live(k) && *k != own) { put(Ref { say: format!("「{}」", name), stamp: None, kan: k, guess: false }); }
        }
        rest = &t[j..]; rest = rest.get(rest.chars().next().map(|c| c.len_utf8()).unwrap_or(0)..).unwrap_or("");
    }
    // 「위쪽에 수정한 내용 참고해서」 「우측이미지처럼」: 이 칸의 그쪽에 가장 가까운 칸 (짐작)
    if !own.is_empty() && doc.live(&own) {
        for (w, dir) in DIRS {
            let Some(i) = memo.find(w) else { continue };
            let tail: String = memo[i..].chars().take(w.chars().count() + 14).collect();
            let tail = tail.split(['.', '\n', ',']).next().unwrap_or("").to_string();
            if !LIKE.iter().any(|l| tail.contains(l)) { continue; }
            if let Some(k) = near(doc, &own, dir) { put(Ref { say: tail.trim().to_string(), stamp: None, kan: k, guess: true }); break; }
        }
        // 「내가 수정한 것 참고해서」: 이 칸에서 작가가 고친 것
        if out.is_empty() && memo.contains("참고") && ["내가 수정", "내가 고친", "내가수정", "내가고친"].iter().any(|w| memo.contains(w)) { out.push(Ref { say: "내가 고친 것".into(), stamp: None, kan: own.clone(), guess: true }); }
    }
    out.truncate(MAX);
    out
}
/// 이 목록의 메모들이 가리키는 칸 (화면이 그 칸의 그림 알맹이만 채우게)
pub fn kans(doc: &PasDoc, only: impl Fn(&Value) -> bool) -> Vec<String> { let mut v: Vec<String> = stamps(doc).iter().filter(|s| only(s)).flat_map(|s| refs(doc, s)).map(|r| r.kan).filter(|k| !k.is_empty()).collect(); v.sort(); v.dedup(); v }
/// 도장 목록(listing)에 「참고」를 붙임. 같은 칸을 여럿이 가리키면 글은 한 번만
pub fn attach<'a>(doc: &PasDoc, list: impl IntoIterator<Item = &'a mut Value>) {
    let mut done: std::collections::HashMap<String, String> = Default::default();
    for o in list {
        let Some(st) = stamps(doc).iter().find(|s| s["번호"] == o["번호"]) else { continue };
        let v: Vec<Value> = refs(doc, st).into_iter().map(|r| {
            let mut x = json!({"가리킨말": r.say});
            if let Some(n) = r.stamp { x["도장"] = json!(n); }
            if r.guess { x["짐작"] = json!(true); }
            if r.kan.is_empty() { x["알림"] = json!("칸에 붙지 않은 도장입니다. 자리와 메모는 그 도장에서 보세요"); return x; }
            x["칸"] = json!(r.kan);
            x["내용"] = json!(match done.get(&r.kan) { Some(no) => format!("{}번 도장의 참고와 같음", no), None => { done.insert(r.kan.clone(), sv(&o["번호"])); trace::report(doc, &r.kan, CHARS) } });
            x
        }).collect();
        if !v.is_empty() { o["참고"] = json!(v); }
    }
}

/// 고친 과정을 읽을 칸: 칸 이름(이름표)이나 도장 번호로
pub fn target(doc: &PasDoc, kan: &Value, stamp: &Value) -> Result<String, String> {
    if !sv(kan).trim().is_empty() { let k = doc.resolve(sv(kan).trim())?; return if doc.live(&k) { Ok(k) } else { Err("그 칸은 빠져 있습니다".into()) }; }
    let no = sv(stamp); let no = no.trim().trim_start_matches('#').to_string();
    if no.is_empty() { return Err("칸(kan)이나 도장 번호(stamp)를 주세요".into()); }
    let s = stamps(doc).iter().find(|s| sv(&s["번호"]) == no).ok_or(format!("{}번 도장이 없습니다", no))?;
    let k = sv(&s["칸"]);
    if doc.live(&k) { Ok(k) } else { Err(format!("{}번 도장은 칸에 붙어 있지 않습니다. 칸 이름으로 물어 주세요", no)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn nos(m: &str) -> Vec<u64> { numbers(m).into_iter().map(|x| x.0).collect() }
    #[test]
    fn finds_numbers() {
        for (m, w) in [("1 참고해서 2도 작업해줘", vec![1]), ("그림을 14,15 칸에 3개가 들어가도록 배치하고 16번처럼", vec![14, 15, 16]), ("28,29에 연하게 조경", vec![28, 29]), ("30번과 똑같은게 여기도 있어", vec![30]), ("이것도 22번하고 같은개념", vec![22]), ("도장 3 보고", vec![3]), ("#4 와 #5", vec![4, 5]),
            ("30,000제곱미터 표시는 맞춰주고", vec![]), ("10쪽, 11쪽은 현상설계", vec![]), ("1:400축척이나 1:500 축척", vec![]), ("30도 돌려줘", vec![]), ("2번째 줄을 5mm 밀어줘", vec![]), ("3.5 참고", vec![]), ("5개 같이", vec![])] { assert_eq!(nos(m), w, "{}", m); }
    }
    fn doc() -> PasDoc {
        let t = |n: u64, k: &str, m: &str| json!({"번호": n, "쪽": 0, "칸": k, "자리": [0.5, 0.5, 0, 0], "메모": m});
        PasDoc { v: json!({"PAS문서": 1, "판번호": 1, "배치표": {"쪽": [{"블록": [{"k": "txt", "label": "위 설명"}, {"k": "txt", "label": "아래 설명"}, {"k": "txt", "label": "옆 설명"}]}]}, "통합정보": {},
            "편집": {"geo": {"0_0": [0, 1, 0, 1], "0_1": [0, 1, 1, 1], "0_2": [1, 1, 0, 1]}, "mm": {"0_0": [10, 10, 50, 30], "0_1": [10, 45, 50, 30], "0_2": [65, 10, 50, 65]}, "txt": {"0_0": "짧게 고친 글"}, "tag": {"0_0": "위 설명", "0_2": "공통-글3"},
                "도장": [t(1, "0_0", "여기 봐줘"), t(2, "0_1", "1 참고해서 2도 작업해 줘"), t(3, "0_1", "위쪽에 수정한 내용 참고해서 내용 정리해줘봐."), t(4, "0_1", "「공통-글3」 처럼"), t(5, "0_1", "줄을 줄여줘"), t(6, "0_0", "내가 수정한것 참고해서 맞춰줘"), t(7, "0_0", "우측이미지처럼")]},
            "기록": [{"때": "20261226-021000", "이름표": "위 설명", "누가": "화면", "명령": {"명령": "칸.글", "칸": "0_0", "글": "짧게 고친 글"}}]}) }
    }
    #[test]
    fn points_to_places() {
        let d = doc();
        let r = |n: usize| refs(&d, &d.ed()["도장"][n - 1]).into_iter().map(|r| (r.stamp, r.kan, r.guess)).collect::<Vec<_>>();
        assert!(r(1).is_empty() && r(5).is_empty());
        assert_eq!(r(2), [(Some(1), "0_0".to_string(), false)]);
        assert_eq!(r(3), [(None, "0_0".to_string(), true)]);
        assert_eq!(r(4), [(None, "0_2".to_string(), false)]);
        assert_eq!(r(6), [(None, "0_0".to_string(), true)]);
        assert_eq!(r(7), [(None, "0_2".to_string(), true)]);
        let mut l = crate::stamp::listing(&d); attach(&d, &mut l);
        assert!(l[0]["참고"].is_null());
        let t = l[1]["참고"][0]["내용"].as_str().unwrap();
        assert!(t.contains("위 설명") && t.contains("1. 글을 고침(7자로)"), "{}", t);
        assert_eq!(l[2]["참고"][0]["내용"], json!("2번 도장의 참고와 같음"));
    }
}
