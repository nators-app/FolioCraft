//! v2.6.27 목차의 페이지 번호가 저절로 맞기 (12-07)
//! 문서에 새 값을 두지 않음: 손으로 쓴 「… 9쪽」 글의 숫자만 지금 번호로 고쳐 적음 → 옛 버전에서도 맞는 번호로 보임.
//! 목차인지는 「이름 + 쪽 · 페이지 · p.」 꼴의 줄이 한 페이지에 셋 이상 있고, 그 이름이 묶음 · 페이지 이름과 맞을 때만 (다른 글의 숫자는 건드리지 않음)
use crate::doc::PasDoc;
use crate::util::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// 페이지 차례 (페이지, 뺀 묶음인가) — 화면의 bundle::page_order와 같은 규칙. 지운 묶음은 없음
pub fn order(doc: &PasDoc) -> Vec<(usize, bool)> {
    let n = doc.page_count();
    let gone: Vec<String> = doc.info()["지운묶음"].as_array().map(|a| a.iter().map(sv).collect()).unwrap_or_default();
    let key = |p: usize| crate::pal::page_bundle(doc.plan(), p);
    let dead = |p: usize| gone.contains(&key(p));
    let mut used = vec![false; n];
    let mut out: Vec<(usize, bool)> = vec![];
    for b in doc.info()["묶음"].as_array().into_iter().flatten() {
        let k = if sv(&b["종류"]) == "프로젝트" { format!("P{}", sv(&b["연번"])) } else if sv(&b["이름"]).trim().is_empty() { sv(&b["종류"]) } else { sv(&b["이름"]).split(" · ").next().unwrap_or("").trim().to_string() };
        let off = sv(&b["상태"]) == "빼기";
        for p in 0..n { if !used[p] && !dead(p) && (key(p) == k || (key(p).starts_with('P') && key(p).trim_start_matches(['P', '0']) == k.trim_start_matches(['P', '0']) && k.starts_with('P'))) { used[p] = true; out.push((p, off)); } }
    }
    // 표에 없는 페이지는 만든 차례의 앞 페이지 바로 뒤에
    for p in 0..n {
        if used[p] || dead(p) { continue; }
        let at = (0..p).rev().find_map(|q| out.iter().position(|x| x.0 == q)).map(|i| i + 1).unwrap_or(0);
        out.insert(at, (p, false));
    }
    out
}
/// 페이지마다 종이에 찍히는 번호 (뺀 묶음 · 번호 없는 페이지는 None)
pub fn numbers(doc: &PasDoc, order: &[(usize, bool)]) -> Vec<Option<usize>> {
    let mut v = vec![None; doc.page_count()];
    let pe = doc.pan_eff();
    let head = |p: usize| doc.plan()["쪽"][p]["헤더"].as_bool().unwrap_or(true);
    let pn = &pe["쪽번호"];
    let (foot, custom) = (pe["바닥글"].is_object(), pn.is_object());
    let start = if !foot && custom { pn["시작"].as_i64().unwrap_or(1).max(0) as usize } else { 1 };
    let end = |p: usize| !head(p) || crate::pal::page_bundle(doc.plan(), p).contains("마무리");
    let mut n = start;
    for (p, off) in order {
        if *off { continue; }
        let skip = if foot { false } else if custom { pn["표지마무리"] == "제외" && end(*p) } else { !head(*p) };
        if skip { continue; }
        if let Some(x) = v.get_mut(*p) { *x = Some(n); }
        n += 1;
    }
    v
}

/// 글 줄 끝의 페이지 번호: (이름 글, 숫자 자리(글자 번호 시작 · 끝), 번호)
fn tail(line: &[char]) -> Option<(String, usize, usize, usize)> {
    let mut e = line.len();
    while e > 0 && (line[e - 1].is_whitespace() || line[e - 1] == ')') { e -= 1; }
    let ends = |w: &str| { let w: Vec<char> = w.chars().collect(); e >= w.len() && line[e - w.len()..e] == w[..] };
    let unit = if ends("페이지") { 3 } else if ends("쪽") { 1 } else { 0 };
    let mut b = e - unit;
    if unit > 0 { while b > 0 && line[b - 1] == ' ' { b -= 1; } }
    let stop = b;
    while b > 0 && line[b - 1].is_ascii_digit() { b -= 1; }
    if b == stop || stop - b > 3 { return None; }
    let mut t = b;
    if unit == 0 {
        // 「p.12」 「P 12」
        while t > 0 && matches!(line[t - 1], ' ' | '.') { t -= 1; }
        if t == 0 || !matches!(line[t - 1], 'p' | 'P') || (t > 1 && line[t - 2].is_alphanumeric()) { return None; }
        t -= 1;
    } else {
        while t > 0 && line[t - 1].is_whitespace() { t -= 1; }
        // 「4–8쪽」 · 「1.5쪽」 은 번호 하나가 아님
        if t > 0 && matches!(line[t - 1], '-' | '–' | '~' | '∼' | '.' | ',' | '/') && t > 1 && line[t - 2].is_ascii_digit() { return None; }
    }
    let n = line[b..stop].iter().collect::<String>().parse().ok()?;
    Some((line[..t].iter().collect(), b, stop, n))
}
/// 견줄 이름: 「 — 」 · 점선 뒤는 떼고 글자만, 앞 번호는 따로
fn title(s: &str) -> (Option<usize>, Vec<char>) {
    let mut s = s.trim();
    for cut in [" — ", " – ", "····", "....", "……", "\t", " | "] { if let Some(i) = s.find(cut) { if !s[..i].trim().is_empty() { s = s[..i].trim(); } } }
    let num: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    let rest = &s[num.len()..];
    let has = !num.is_empty() && num.len() <= 2 && rest.starts_with([' ', '.', '·', ')']);
    (if has { num.parse().ok() } else { None }, (if has { rest } else { s }).chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect())
}
fn pairs(t: &[char]) -> BTreeSet<(char, char)> { t.windows(2).map(|w| (w[0], w[1])).collect() }
fn like(t: &[char], cand: &[char]) -> f64 {
    let (a, b) = (pairs(t), pairs(cand));
    if a.is_empty() || b.is_empty() { return 0.0; }
    a.intersection(&b).count() as f64 / a.len() as f64
}

/// 목차 한 줄
#[derive(Debug, Clone, PartialEq)]
pub struct Row { pub page: usize, pub kan: String, at: At, from: usize, to: usize, pub name: String, pub old: usize, /** 그 이름의 페이지 */ pub target: usize, /** 지금 번호 (뺀 묶음이면 None) */ pub want: Option<usize> }
impl Row { /// 복합 칸의 몇째 조각인가
    pub fn part(&self) -> Option<usize> { if let At::Part(j) = self.at { Some(j) } else { None } } }
#[derive(Debug, Clone, PartialEq)]
enum At { Text, Part(usize), Cell(usize, usize) }

fn goals(doc: &PasDoc) -> Vec<(usize, bool, Option<usize>, Vec<char>)> {
    let mut v = vec![];
    let bare = |s: &str| s.split_once(" · ").filter(|x| x.0.starts_with("프로젝트") || x.0.starts_with('P')).map(|x| x.1.to_string()).unwrap_or(s.to_string());
    for b in doc.info()["묶음"].as_array().into_iter().flatten() {
        let no = sv(&b["연번"]);
        let name = sv(&b["이름"]);
        let pj = sv(&b["종류"]) == "프로젝트";
        let ps = if pj { let n = no.trim_start_matches(['P', '0']).to_string(); (0..doc.page_count()).filter(|p| { let k = crate::pal::page_bundle(doc.plan(), *p); k.starts_with('P') && k.trim_start_matches(['P', '0']) == n }).collect() } else { doc.bundle_pages(&name) };
        let Some(p) = ps.first().copied() else { continue };
        let ord = if pj { no.trim_start_matches('P').parse().ok() } else { None };
        for t in [bare(&name), bare(&sv(&doc.plan()["쪽"][p]["묶음"])), sv(&doc.info()["프로젝트정보"][&no]["짧은이름"])] { let t = title(&t).1; if t.len() > 1 { v.push((p, true, ord, t)); } }
    }
    for p in 0..doc.page_count() { let g = &doc.plan()["쪽"][p]; for f in ["이름", "대제목"] { let t = title(&sv(&g[f])).1; if t.len() > 2 { v.push((p, false, None, t)); } } }
    v
}
/// 문서의 목차 줄들 (목차로 볼 만한 페이지에서만)
pub fn rows(doc: &PasDoc, nums: &[Option<usize>]) -> Vec<Row> {
    let goals = goals(doc);
    let find = |name: &str| -> Option<usize> {
        let (ord, t) = title(name);
        if t.len() < 2 { return None; }
        let mut best: Vec<(f64, usize)> = vec![];
        for (p, bundle, o, c) in &goals {
            let s = like(&t, c);
            if s < if *bundle { 0.5 } else { 0.8 } { continue; }
            let s = s + if *bundle { 0.05 } else { 0.0 } + if ord.is_some() && ord == *o { 0.2 } else { 0.0 };
            match best.iter_mut().find(|b| b.1 == *p) { Some(b) => b.0 = b.0.max(s), None => best.push((s, *p)) }
        }
        best.sort_by(|a, b| b.0.total_cmp(&a.0));
        match (best.first(), best.get(1)) { (Some(a), Some(b)) if a.0 - b.0 < 0.1 => None, (Some(a), _) => Some(a.1), _ => None }
    };
    let mut out = vec![];
    for page in 0..doc.page_count() {
        let mut here: Vec<Row> = vec![];
        for k in doc.page_keys(page) {
            let d = &doc.ed()["dat"][&k];
            let scan = |here: &mut Vec<Row>, at: At, t: &str| {
                let ch: Vec<char> = t.chars().collect();
                let (mut s, mut prev) = (0, String::new());
                for l in ch.split(|c| *c == '\n') {
                    if let Some((name, b, e, old)) = tail(l) {
                        let name = if name.trim().is_empty() { prev.clone() } else { name };
                        if let Some(target) = find(&name) { here.push(Row { page, kan: k.clone(), at: at.clone(), from: s + b, to: s + e, name: name.trim().to_string(), old, target, want: nums.get(target).copied().flatten() }); }
                    }
                    if l.iter().any(|c| !c.is_whitespace()) { prev = l.iter().collect(); }
                    s += l.len() + 1;
                }
            };
            if d["종류"] == "복합" { for (j, p) in d["칸"].as_array().into_iter().flatten().enumerate() { scan(&mut here, At::Part(j), &sv(&p["text"])); } }
            else if d["표"].is_array() {
                for (r, row) in d["표"].as_array().into_iter().flatten().enumerate() {
                    let cells: Vec<String> = row.as_array().into_iter().flatten().map(sv).collect();
                    for (c, x) in cells.iter().enumerate() {
                        // 목차 표의 맨 끝 숫자 칸: 이름은 같은 줄의 다른 칸들
                        let t = x.trim();
                        if d["종류"] == "목차" && c > 0 && c + 1 == cells.len() && !t.is_empty() && t.len() <= 3 && t.chars().all(|c| c.is_ascii_digit()) {
                            if let (Some(target), Ok(old)) = (find(&cells[..c].join(" ")), t.parse()) { let b = x.chars().take_while(|c| c.is_whitespace()).count(); here.push(Row { page, kan: k.clone(), at: At::Cell(r, c), from: b, to: b + t.len(), name: cells[..c].join(" ").trim().into(), old, target, want: nums.get(target).copied().flatten() }); }
                        } else { scan(&mut here, At::Cell(r, c), x); }
                    }
                }
            }
            else if !d.is_object() || doc.ed()["txt"].get(&k).is_some() {
                let t = match doc.ed()["rt"][&k].as_array() { Some(rs) => rs.iter().map(|r| sv(&r["t"])).collect(), None => doc.text(&k) };
                scan(&mut here, At::Text, &t);
            }
        }
        if here.iter().map(|r| r.target).collect::<BTreeSet<_>>().len() >= 3 { out.append(&mut here); }
    }
    out
}
fn put(t: &str, from: usize, to: usize, n: usize) -> String {
    let c: Vec<char> = t.chars().collect();
    let old = &c[from.min(c.len())..to.min(c.len())];
    let s = if old.len() > 1 && old[0] == '0' { format!("{:0w$}", n, w = old.len()) } else { n.to_string() }; // 「04쪽」이면 자릿수를 지킴
    c[..from.min(c.len())].iter().collect::<String>() + &s + &c[to.min(c.len())..].iter().collect::<String>()
}
#[derive(Debug, Default, PartialEq)]
pub struct Fixed { pub changed: usize, pub locked: usize, pub kans: Vec<String>, /** 목차에 있지만 지금은 뺀 묶음 */ pub off: Vec<String> }
/// 목차 번호를 지금 번호로 고쳐 적음. 잠긴 칸은 두고 셈
pub fn fix(doc: &mut PasDoc, nums: &[Option<usize>]) -> Fixed {
    let mut f = Fixed::default();
    let mut list = rows(doc, nums);
    // 같은 글 안에서는 뒤에서부터 (앞 자리가 밀리지 않게)
    list.sort_by(|a, b| (&a.kan, b.from).cmp(&(&b.kan, a.from)));
    for r in list {
        let Some(n) = r.want else { if !f.off.contains(&r.name) { f.off.push(r.name.clone()); } continue };
        if n == r.old { continue; }
        let lv = doc.lock_of(&r.kan);
        if !(lv == "자유" || (lv == "글만" && !matches!(r.at, At::Part(_)))) { f.locked += 1; continue; }
        let k = &r.kan;
        let before = match &r.at {
            At::Part(j) => { let v = &mut doc.v["편집"]["dat"][k]["칸"][*j]["text"]; let t = sv(v); *v = json!(put(&t, r.from, r.to, n)); t }
            At::Cell(a, b) => { let v = &mut doc.v["편집"]["dat"][k]["표"][*a][*b]; let t = sv(v); *v = json!(put(&t, r.from, r.to, n)); t }
            At::Text => {
                if doc.ed()["rt"][k].is_array() {
                    let mut at = 0;
                    let mut whole = String::new();
                    let mut done = false;
                    for run in doc.v["편집"]["rt"][k].as_array_mut().into_iter().flatten() {
                        let t = sv(&run["t"]);
                        let len = t.chars().count();
                        let (a, b) = (r.from.max(at), r.to.min(at + len));
                        let t2 = if a < b { let c: Vec<char> = t.chars().collect(); if done { c[..a - at].iter().collect::<String>() + &c[b - at..].iter().collect::<String>() } else { done = true; put(&t, a - at, b - at, n) } } else { t };
                        at += len;
                        whole += &t2;
                        run["t"] = json!(t2);
                    }
                    doc.v["편집"]["txt"][k] = json!(whole);
                    String::new()
                } else { let t = doc.text(k); doc.v["편집"]["txt"][k] = json!(put(&t, r.from, r.to, n)); t }
            }
        };
        // 칸 이름에 같은 글이 들어 있으면 이름도 (목록 · 검사에 보이는 이름)
        let l = doc.label(k);
        if !before.is_empty() && !before.contains('\n') && l == before && lv == "자유" { doc.v["편집"]["lab"][k] = json!(put(&l, r.from, r.to, n)); }
        f.changed += 1;
        if !f.kans.contains(k) { f.kans.push(k.clone()); }
    }
    f
}
/// 고칠 수 있는 목차 칸들 (되돌리기 사진을 찍을 곳)
pub fn kans(doc: &PasDoc) -> Vec<String> { let mut v: Vec<String> = rows(doc, &[]).into_iter().map(|r| r.kan).collect(); v.dedup(); v }
/// 지금 차례 그대로 고침
pub fn fix_now(doc: &mut PasDoc) -> Fixed { let n = numbers(doc, &order(doc)); fix(doc, &n) }
/// 알릴 말 (바뀐 것이 없으면 빈 글)
pub fn said(f: &Fixed) -> String {
    let mut s = vec![];
    if f.changed > 0 { s.push(format!("목차 번호 {}곳도 맞춤", f.changed)); }
    if f.locked > 0 { s.push(format!("잠긴 목차 {}곳은 그대로", f.locked)); }
    if !f.off.is_empty() { s.push(format!("목차에 뺀 묶음 {}줄이 남아 있음", f.off.len())); }
    s.join(" · ")
}
/// 페이지 차례를 바꿔 굳힌 배치표의 목차 글을 고침 (화면의 「페이지 차례」)
pub fn fix_plan(plan: &mut Value, info: &Value) -> Fixed {
    let Ok(l) = crate::doc::load_value(json!({"PAS문서": 1, "판번호": 1, "배치표": plan.clone(), "통합정보": info.clone(), "그림": {}, "기록": []}), "") else { return Fixed::default() };
    let mut d = l.doc;
    let f = fix_now(&mut d);
    for k in &f.kans {
        let Some((p, b)) = k.split_once('_').and_then(|(p, b)| Some((p.parse::<usize>().ok()?, b.parse::<usize>().ok()?))) else { continue };
        let ed = d.ed();
        let bl = &mut plan["쪽"][p]["블록"][b];
        if !bl.is_object() { continue; }
        if let Some(t) = ed["txt"].get(k).filter(|t| t.is_string()) { bl["text"] = t.clone(); }
        if ed["rt"][k].is_array() { bl["서식글"] = ed["rt"][k].clone(); }
        if let Some(t) = ed["lab"].get(k).filter(|t| t.is_string()) { bl["label"] = t.clone(); }
        if bl["자료"].is_object() {
            for (j, q) in ed["dat"][k]["칸"].as_array().into_iter().flatten().enumerate() { if let Some(o) = bl["자료"]["칸"].get_mut(j) { if q["text"].is_string() { o["text"] = q["text"].clone(); } } }
            if ed["dat"][k]["표"].is_array() { bl["자료"]["표"] = ed["dat"][k]["표"].clone(); }
        }
    }
    f
}

#[cfg(test)]
mod t {
    use super::*;
    fn doc() -> PasDoc {
        let pg = |n: &str, m: &str, z: &str, b: Value| json!({"이름": n, "묶음": m, "구역": z, "헤더": true, "블록": b});
        let part = |t: &str| json!({"k": "mix", "label": t, "c": 0, "n": 3, "r": 0, "m": 3, "text": "", "자료": {"종류": "복합", "칸": [{"id": "0", "k": "img", "x": 0, "y": 0, "w": 1, "h": 0.8}, {"id": "1", "k": "txt", "x": 0, "y": 0.8, "w": 1, "h": 0.2, "text": t}]}});
        let plan = json!({"판": {"w": 420, "h": 297, "cols": 12, "rows": 12, "바닥글": {"글": "x"}}, "쪽": [
            pg("목차", "공통", "C", json!([part("01 가나다라 연구시설 — 2023 · 2쪽"), part("02 마바사 사무실 — 2024 · 4쪽"), {"k": "txt", "label": "", "c": 0, "n": 3, "r": 6, "m": 3, "text": "03 아자차카 주차장 — 2025 · 05쪽\n도면은 모두 45쪽"}])),
            pg("오프닝", "프로젝트1 · 가나다라첨단연구시설", "P01", json!([])), pg("평면", "프로젝트1 · 가나다라첨단연구시설", "P01", json!([])),
            pg("오프닝", "프로젝트2 · 마바사 문화관사무실", "P02", json!([])), pg("오프닝", "프로젝트3 · 아자차카지하주차장", "P03", json!([{"k": "txt", "label": "", "c": 0, "n": 3, "r": 6, "m": 3, "text": "마바사 사무실 참고 9쪽"}]))]});
        let b = |k: &str, n: &str, i: &str| json!({"종류": k, "이름": n, "연번": i, "상태": "쓰기"});
        let info = json!({"묶음": [b("공통", "공통", ""), b("프로젝트", "프로젝트1 · 가나다라첨단연구시설", "01"), b("프로젝트", "프로젝트2 · 마바사 문화관사무실", "02"), b("프로젝트", "프로젝트3 · 아자차카지하주차장", "03")]});
        crate::doc::load_value(json!({"PAS문서": 1, "판번호": 1, "배치표": plan, "통합정보": info}), "t").unwrap().doc
    }
    #[test]
    fn follows_order() {
        let mut d = doc();
        assert_eq!(fix_now(&mut d), Fixed::default(), "맞는 번호는 그대로");
        let a = crate::cmd::apply(&mut d, &json!({"명령": "묶음.순서", "순서": ["프로젝트3", "프로젝트2", "프로젝트1"]}), "화면", "t").unwrap();
        assert!(a.said.contains("목차 번호 3곳"), "{}", a.said);
        assert_eq!(d.ed()["dat"]["0_0"]["칸"][1]["text"], "01 가나다라 연구시설 — 2023 · 4쪽");
        assert_eq!(d.ed()["lab"]["0_0"], "01 가나다라 연구시설 — 2023 · 4쪽");
        assert_eq!(d.ed()["dat"]["0_1"]["칸"][1]["text"], "02 마바사 사무실 — 2024 · 3쪽");
        assert_eq!(d.text("0_2"), "03 아자차카 주차장 — 2025 · 02쪽\n도면은 모두 45쪽");
        assert_eq!(d.text("4_0"), "마바사 사무실 참고 9쪽", "목차가 아닌 페이지는 그대로");
        crate::cmd::apply(&mut d, &a.inverse, "화면", "t").unwrap();
        assert_eq!(d.text("0_2"), "03 아자차카 주차장 — 2025 · 05쪽\n도면은 모두 45쪽");
        assert_eq!(d.ed()["dat"]["0_0"]["칸"][1]["text"], "01 가나다라 연구시설 — 2023 · 2쪽");
    }
    #[test]
    fn out_and_lock_and_runs() {
        let mut d = doc();
        d.v["편집"]["lock"]["0_0"] = json!("잠김");
        d.v["편집"]["rt"]["0_2"] = json!([{"t": "03 아자차카 주차장 — ", "b": true}, {"t": "2025 · 0"}, {"t": "5쪽", "c": "#112233"}]);
        d.v["편집"]["txt"]["0_2"] = json!("03 아자차카 주차장 — 2025 · 05쪽");
        let a = crate::cmd::apply(&mut d, &json!({"명령": "묶음.빼기", "묶음": "프로젝트1"}), "AI", "t").unwrap();
        assert!(a.said.contains("뺀 묶음 1줄"), "{}", a.said);
        assert_eq!(d.ed()["dat"]["0_1"]["칸"][1]["text"], "02 마바사 사무실 — 2024 · 2쪽");
        assert_eq!(d.text("0_2").chars().rev().take(2).collect::<String>(), "쪽3");
        assert_eq!(d.ed()["rt"]["0_2"][2]["c"], "#112233");
        let mut d = doc();
        d.v["편집"]["lock"]["0_0"] = json!("잠김");
        crate::cmd::apply(&mut d, &json!({"명령": "묶음.순서", "순서": ["프로젝트3", "프로젝트2", "프로젝트1"]}), "화면", "t").unwrap();
        assert_eq!(d.ed()["dat"]["0_0"]["칸"][1]["text"], "01 가나다라 연구시설 — 2023 · 2쪽", "잠긴 칸은 그대로");
    }
    #[test]
    fn plan_after_move() {
        let d = doc();
        let mut plan = d.plan().clone();
        crate::pages::arrange(&mut plan, &[json!({"쪽": 0}), json!({"빈": 1}), json!({"쪽": 1}), json!({"쪽": 2}), json!({"쪽": 3}), json!({"쪽": 4})]).unwrap();
        assert_eq!(fix_plan(&mut plan, d.info()).changed, 2, "묶음 첫 페이지(새 빈 페이지)는 2, 뒤 둘은 하나씩 밀림");
        assert!(sv(&plan["쪽"][0]["블록"][1]["자료"]["칸"][1]["text"]).ends_with("5쪽"));
        assert!(sv(&plan["쪽"][0]["블록"][2]["text"]).contains("06쪽"));
    }
    #[test]
    fn tails() {
        let f = |s: &str| tail(&s.chars().collect::<Vec<_>>()).map(|x| (x.0.trim().to_string(), x.3));
        assert_eq!(f("집 — 12쪽"), Some(("집 —".into(), 12)));
        assert_eq!(f("집 ···· p.7"), Some(("집 ····".into(), 7)));
        assert_eq!(f("집 3 페이지 "), Some(("집".into(), 3)));
        for bad in ["집 4–8쪽", "집 1.5쪽", "집 2024", "집 step 3", "쪽", "집 1234쪽"] { assert_eq!(f(bad), None, "{}", bad); }
    }
}
