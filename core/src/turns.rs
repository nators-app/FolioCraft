//! 차례표 — 도장이 많을 때 AI가 한 번에 조금씩만 읽고 N차로 나눠 하게
//! (작가의 말 「전체 양을 한번 계산한뒤에 작업 시퀀스를 편성」 「1번이 1페이에 있는데 9번이 16페이지에 있을수도 있잖아 … 하나로 묶어서」 「6000자 분량씩」)
//! - 서로 부르는 도장(「1 참고해서」) · 같은 칸을 가리키는 도장은 페이지가 멀어도 한 묶음이고 먼저 함
//! - 문서에 저장하는 값은 없음: 끝난 차는 「받기를 기다리는 제안」과 「지워진 도장」으로 앎. 그래서 끊겨도 남은 것부터 이어 감
use crate::doc::PasDoc;
use crate::util::sv;
use crate::{refer, stamp};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};

/// AI가 한 번에 받는 글자 수
pub const PART: usize = 6_000;
/// 그 가운데 차례표와 알림이 쓰는 몫
const TABLE: usize = 1_000;
const ROOM: usize = PART - TABLE;
/// 한 묶음(한 차)의 글자 수. 6,000자를 넘는 몫은 같은 차 안에서 이어 읽음
pub const GROUP: usize = 20_000;
/// 한 차의 도장 수
const COUNT: usize = 10;

/// 한 차: 도장 번호 · 페이지(1부터) · 글자 수 · 서로 이어진 도장이 있나
#[derive(Debug, Clone, PartialEq)]
pub struct Turn { pub stamps: Vec<u64>, pub pages: Vec<usize>, pub chars: usize, pub tied: bool }
impl Turn { fn line(&self, n: usize) -> String { let j = |v: Vec<String>| { let more = v.len().saturating_sub(12); v.into_iter().take(12).collect::<Vec<_>>().join("·") + &if more > 0 { format!(" 외 {}", more) } else { String::new() } }; format!("{}차: 도장 {}번 ({}페이지) {}자{}", n, j(self.stamps.iter().map(|x| x.to_string()).collect()), j(self.pages.iter().map(|x| x.to_string()).collect()), self.chars, if self.tied { " · 서로 이어진 도장" } else { "" }) } }

fn len(v: &Value) -> usize { v.to_string().chars().count() }
fn no(v: &Value) -> u64 { v["번호"].as_u64().unwrap_or(0) }
fn cap(v: &mut Value, k: &str, n: usize) { if let Some(s) = v.get(k).and_then(|x| x.as_str()).filter(|s| s.chars().count() > n) { v[k] = json!(s.chars().take(n).collect::<String>() + "…"); } }

/// 아직 받기를 기다리는 제안이 이미 다룬 도장들. props = 문서 폴더 「제안」의 것 (받거나 버리면 거기서 빠짐)
pub fn proposed<'a>(doc: &PasDoc, props: impl IntoIterator<Item = &'a Value>) -> BTreeSet<u64> {
    let live: BTreeSet<u64> = doc.ed()["도장"].as_array().into_iter().flatten().map(no).collect();
    props.into_iter().flat_map(|p| match &p["명령"] { Value::Array(a) => a.clone(), x => vec![x.clone()] })
        .filter(|c| matches!(sv(&c["명령"]).as_str(), "도장.답" | "도장.지움") && !c["읽은도장"].is_null() && stamp::stale(doc, c).is_none())
        .filter_map(|c| sv(&c["번호"]).trim_start_matches('#').parse().ok()).filter(|n| live.contains(n)).collect()
}

/// 목록(stamp::listing에서 고른 것)을 차례로 나눔
pub fn plan(doc: &PasDoc, list: &[Value]) -> Vec<Turn> {
    let mut all = list.to_vec();
    // 참고까지 붙은 글자 수. 같은 참고를 나누지 않으므로 넉넉한 어림
    for x in all.iter_mut() { refer::attach(doc, std::iter::once(x)); }
    let at: HashMap<u64, usize> = all.iter().enumerate().map(|(i, x)| (no(x), i)).collect();
    // 묶기: 가리킨 도장 · 가리킨 칸에 찍힌 도장 · 같은 칸을 가리키는 도장
    let mut up: Vec<usize> = (0..all.len()).collect();
    fn root(up: &mut [usize], mut i: usize) -> usize { while up[i] != i { up[i] = up[up[i]]; i = up[i]; } i }
    let mut kan: HashMap<String, usize> = HashMap::new();
    let mut need: Vec<Vec<usize>> = vec![vec![]; all.len()];
    let on: HashMap<String, usize> = all.iter().enumerate().rev().map(|(i, x)| (sv(&x["칸"]), i)).filter(|x| !x.0.is_empty()).collect();
    for i in 0..all.len() {
        for r in all[i]["참고"].as_array().cloned().unwrap_or_default() {
            let k = sv(&r["칸"]);
            let mut tie = vec![];
            if let Some(j) = r["도장"].as_u64().and_then(|n| at.get(&n).copied()) { tie.push(j); need[i].push(j); }
            if !k.is_empty() { if let Some(&j) = on.get(&k) { tie.push(j); need[i].push(j); } tie.push(*kan.entry(k).or_insert(i)); }
            for j in tie { let (a, b) = (root(&mut up, i), root(&mut up, j)); if a != b { up[a.max(b)] = a.min(b); } }
        }
    }
    let mut groups: Vec<(usize, Vec<usize>)> = vec![];
    for i in 0..all.len() { let r = root(&mut up, i); match groups.iter_mut().find(|g| g.0 == r) { Some(g) => g.1.push(i), None => groups.push((r, vec![i])) } }
    // 가리킨 것이 가리키는 것보다 앞에
    for g in groups.iter_mut() {
        let mut o: Vec<usize> = vec![];
        fn go(i: usize, need: &[Vec<usize>], o: &mut Vec<usize>, on: &mut Vec<usize>) { if o.contains(&i) || on.contains(&i) { return; } on.push(i); for j in &need[i] { go(*j, need, o, on); } on.pop(); o.push(i); }
        for i in &g.1 { go(*i, &need, &mut o, &mut vec![]); }
        g.1 = o;
    }
    groups.sort_by_key(|g| g.1.len() < 2); // 이어진 묶음 먼저, 나머지는 찍은 차례대로
    let size = |g: &[usize]| g.iter().map(|i| len(&all[*i]) + 1).sum::<usize>();
    let mut out: Vec<(Vec<usize>, usize, bool)> = vec![];
    let mut add = |g: &[usize], tied: bool| {
        let n = size(g);
        match out.last_mut() { Some(l) if l.1 + n <= ROOM && l.0.len() + g.len() <= COUNT => { l.0.extend(g); l.1 += n; l.2 |= tied; } _ => out.push((g.to_vec(), n, tied)) }
    };
    for (_, g) in &groups {
        // 한 묶음이 2만 자를 넘으면 거기서 나눔
        let mut cur: Vec<usize> = vec![];
        for i in g { if !cur.is_empty() && size(&cur) + len(&all[*i]) > GROUP { add(&cur, true); cur.clear(); } cur.push(*i); }
        add(&cur, g.len() > 1);
    }
    out.into_iter().map(|(g, chars, tied)| Turn { stamps: g.iter().map(|i| no(&all[*i])).collect(), pages: g.iter().filter_map(|i| all[*i]["쪽"].as_u64()).map(|p| p as usize + 1).collect::<BTreeSet<_>>().into_iter().collect(), chars, tied }).collect()
}

/// AI에게 한 번에 줄 것
pub struct Give { /** 이번에 읽힌 도장들 (참고까지 붙음) */ pub here: Vec<Value>, /** AI에게 갈 글. 한 번에 다 들어가면 None (목록만 주면 됨) */ pub note: Option<Value> }
/// 도장 목록에서 이번에 줄 몫. want = 번호를 골라 물었으면 그 번호들, done = 이미 제안한 도장
pub fn give(doc: &PasDoc, list: &[Value], want: &[u64], done: &BTreeSet<u64>) -> Give {
    let mark = |l: &mut Vec<Value>| for x in l.iter_mut().filter(|x| done.contains(&no(x))) { x["제안함"] = json!(true); };
    if want.is_empty() {
        let mut l = list.to_vec();
        refer::attach(doc, &mut l); mark(&mut l);
        if l.len() <= COUNT && len(&json!(l)) <= PART { return Give { here: l, note: None }; }
    }
    let left: Vec<Value> = list.iter().filter(|x| !done.contains(&no(x))).cloned().collect();
    let turns = plan(doc, &left);
    let pick: Vec<u64> = if want.is_empty() { turns.first().map(|t| t.stamps.clone()).unwrap_or_default() } else { want.to_vec() };
    let mut l: Vec<Value> = pick.iter().filter_map(|n| list.iter().find(|x| no(x) == *n)).cloned().collect();
    refer::attach(doc, &mut l); mark(&mut l);
    // 넘치면 관련된 조각만: 칸 글과 참고를 줄이고, 그래도 넘치는 몫은 이어 읽게
    if len(&json!(l)) > ROOM { for x in l.iter_mut() { cap(x, "칸글", 80); if let Some(r) = x.get_mut("참고").and_then(|r| r.as_array_mut()) { for y in r { cap(y, "내용", 600); } } } }
    let (mut here, mut n) = (vec![], 0);
    let mut rest: Vec<u64> = vec![];
    for mut x in l {
        // 같은 참고라고만 적힌 것은 그 도장이 이번에 함께 갈 때만 통함
        if let Some(r) = x.get_mut("참고").and_then(|r| r.as_array_mut()) { for y in r { if let Some(o) = y["내용"].as_str().and_then(|s| s.strip_suffix("번 도장의 참고와 같음")).map(String::from) { if !here.iter().any(|h: &Value| sv(&h["번호"]) == o) { y["내용"] = json!(crate::trace::report(doc, &sv(&y["칸"]), 600)); } } } }
        let s = len(&x) + 1;
        if !rest.is_empty() || !here.is_empty() && n + s > ROOM { rest.push(no(&x)); continue; }
        n += s; here.push(x);
    }
    let miss: Vec<u64> = want.iter().filter(|n| !list.iter().any(|x| no(x) == **n)).copied().collect();
    let i = turns.iter().position(|t| t.stamps.iter().any(|n| pick.contains(n)));
    let next = turns.get(i.map(|i| i + 1).unwrap_or(0));
    let mut o = json!({"모두": list.len(), "차례": turns.iter().enumerate().take(12).map(|(i, t)| t.line(i + 1)).collect::<Vec<_>>()});
    if turns.len() > 12 { o["차례"].as_array_mut().unwrap().push(json!(format!("그 뒤 {}차까지", turns.len()))); }
    if turns.is_empty() { o["차례"] = json!("모든 도장에 이미 제안을 냈습니다. 작가가 받거나 버리기를 기다립니다"); }
    if !done.is_empty() { o["이미제안"] = json!(done.iter().take(40).collect::<Vec<_>>()); }
    if let Some(i) = i { o["지금"] = json!(format!("{}차 가운데 {}차", turns.len(), i + 1)); }
    if !miss.is_empty() { o["없는번호"] = json!(miss.iter().take(20).collect::<Vec<_>>()); }
    if !rest.is_empty() { o["이어읽기"] = json!({"stamps": rest}); }
    if let Some(t) = next.filter(|_| i.is_some()) { o["다음차"] = json!({"stamps": t.stamps}); }
    o["하는법"] = json!("이번 차의 도장만 고쳐 제안 하나를 냅니다. 「이어읽기」가 있으면 그것까지 읽고 냅니다. 제안을 낸 뒤 다음차를 읽어 되풀이합니다. 앞 차의 글을 기억할 필요는 없습니다.");
    if here.iter().any(|x: &Value| !x["참고"].is_null()) { o["참고하는법"] = json!(crate::pic::HOW); }
    o["여기"] = json!(here);
    Give { here, note: Some(o) }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// 200페이지 · 페이지마다 칸 하나 (지어낸 것)
    fn doc(stamps: &[(u64, usize, &str)]) -> PasDoc {
        let long = "지어낸 칸 글입니다. ".repeat(30);
        let mut ed = json!({"geo": {}, "txt": {}, "도장": []});
        for p in 0..200 { ed["geo"][format!("{}_0", p)] = json!([0, 1, 0, 1]); ed["txt"][format!("{}_0", p)] = json!(long); }
        ed["도장"] = json!(stamps.iter().map(|(n, p, m)| json!({"번호": n, "id": format!("s{}", n), "쪽": p, "칸": format!("{}_0", p), "자리": [0.5, 0.5, 0, 0], "메모": m, "누가": "작가"})).collect::<Vec<_>>());
        PasDoc { v: json!({"PAS문서": 1, "판번호": 1, "배치표": {"쪽": (0..200).map(|p| json!({"이름": format!("쪽{}", p), "블록": [{"이름": "글", "종류": "txt"}]})).collect::<Vec<_>>()}, "통합정보": {}, "편집": ed, "기록": []}) }
    }
    #[test]
    fn small_list_stays_whole() {
        let d = doc(&[(1, 0, "글 고침"), (2, 5, "1 참고해서 2도")]);
        let g = give(&d, &stamp::listing(&d), &[], &BTreeSet::new());
        assert!(g.note.is_none()); assert_eq!(g.here.len(), 2); assert_eq!(g.here[1]["참고"][0]["도장"], 1);
    }
    #[test]
    fn far_pages_tied_first_and_all_covered() {
        let memo = "이 부분의 글을 조금 더 짧게 다듬고 줄을 맞춰 주세요. ".repeat(4);
        let mut v: Vec<(u64, usize, &str)> = (1..=60).map(|n| (n, (n as usize * 3) % 200, memo.as_str())).collect();
        v[39].2 = "7번처럼 고쳐 줘"; v[49].2 = "40번 참고해서 해 줘"; v[24].2 = "24번하고 같은 개념으로";
        let d = doc(&v);
        let l = stamp::listing(&d);
        let t = plan(&d, &l);
        assert!(t.len() > 5, "{}", t.len());
        assert!(t[0].tied && [7, 40, 50, 24, 25].iter().all(|n| t[0].stamps.contains(n)), "{:?}", t[0]);
        let at = |n: u64| t[0].stamps.iter().position(|x| *x == n).unwrap();
        assert!(at(7) < at(40) && at(40) < at(50) && at(24) < at(25));
        let mut all: Vec<u64> = t.iter().flat_map(|x| x.stamps.clone()).collect(); all.sort(); assert_eq!(all, (1..=60).collect::<Vec<_>>(), "빠지거나 겹치는 도장 없음");
        assert!(t.iter().all(|x| x.chars <= ROOM && x.stamps.len() <= COUNT));
        // 읽고 → 제안 내고 → 끊겼다 다시: 언제나 6,000자 아래로, 남은 것부터
        let (mut done, mut n) = (BTreeSet::new(), 0);
        let seen = stamp::seen(&d);
        let mut props: Vec<Value> = vec![];
        loop {
            let g = give(&d, &l, &[], &done);
            let o = g.note.unwrap_or(json!(g.here));
            assert!(len(&o) <= PART, "{}자", len(&o));
            if g.here.iter().all(|x| x["제안함"] == true) { break; }
            let mut c: Vec<Value> = g.here.iter().filter(|x| x["제안함"].is_null()).map(|x| json!({"명령": "도장.지움", "번호": x["번호"]})).collect();
            stamp::pin(&mut c, &seen); props.push(json!({"명령": c}));
            done = proposed(&d, &props); n += 1; assert!(n < 40);
        }
        assert_eq!(done.len(), 60); assert_eq!(n, t.len());
        // 문서에서 바뀐 도장(메모가 달라짐)의 제안은 한 것으로 치지 않음
        let mut d2 = d.clone(); d2.v["편집"]["도장"][0]["메모"] = json!("다른 부탁");
        assert_eq!(proposed(&d2, &props).len(), 59);
    }
    #[test]
    fn big_group_reads_on() {
        let memo = format!("1번처럼 해 주세요. {}", "길게 적은 부탁입니다. ".repeat(60));
        let v: Vec<(u64, usize, &str)> = (1..=9).map(|n| (n, n as usize * 20, if n == 1 { "이 칸은 내가 고침" } else { memo.as_str() })).collect();
        let d = doc(&v); let l = stamp::listing(&d); let none = BTreeSet::new();
        let t = plan(&d, &l); assert_eq!(t.len(), 1, "2만 자까지는 한 차"); assert!(t[0].chars > PART);
        let (mut want, mut got) = (vec![], vec![]);
        for _ in 0..9 {
            let g = give(&d, &l, &want, &none); let o = g.note.unwrap();
            assert!(len(&o) <= PART + 200, "{}", len(&o));
            for x in &g.here { got.push(no(x)); if no(x) > 1 { assert!(x["참고"][0]["내용"].is_string()); } }
            want = o["이어읽기"]["stamps"].as_array().into_iter().flatten().filter_map(|x| x.as_u64()).collect();
            if want.is_empty() { break; }
        }
        assert_eq!(got, (1..=9).collect::<Vec<_>>());
        let g = give(&d, &l, &[3, 99], &none); assert_eq!(g.note.unwrap()["없는번호"], json!([99])); assert_eq!(g.here.len(), 1);
    }
}
