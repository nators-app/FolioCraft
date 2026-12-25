//! v2.6.24 그림에서 나눈 칸 → 프리셋 · 「칸 채우기」 부탁 글 · 답 검사 · 명령
//!
//! AI(작은 로컬 AI도)에게는 칸 목록과 쓸 그림 목록만 짧게 주고, 답은 {"1":{"그림":"3_2"},"2":{"글":"…"}} 하나.
//! PAS가 답을 칸마다 검사해 틀린 칸만 다시 물을 글을 만들고, 다 맞으면 있는 명령(칸.넣기 · 칸.글 · 칸.그림 · 표.붙여넣기)으로 바꿈.
use crate::imgrid::Found;
use crate::{util::Grid, PasDoc};
use serde_json::{json, Map, Value};

pub const BUNDLE: &str = "그림에서 나눈 칸";
pub const FOLDER: &str = "90_그림에서_나눈_칸";
const MOST: usize = 60;

fn sv(v: &Value) -> String { v.as_str().unwrap_or("").to_string() }
/// 종류 이름 → 프리셋 슬롯 종류 (제목은 글 칸)
pub fn slot_kind(k: &str) -> &'static str { match k { "그림" => "img", "도면" => "dwg", "표" => "tbl", _ => "txt" } }

/// 찾은 칸 → 번호를 붙인 목록. 번호는 위에서 아래, 왼쪽에서 오른쪽
pub fn cells(f: &Found) -> Value {
    let mut v: Vec<_> = f.cells.iter().filter(|c| c.1 != "빈 곳").collect();
    v.sort_by_key(|c| (c.0[2], c.0[0]));
    let list: Vec<Value> = v.iter().enumerate().map(|(i, c)| json!({"번호": i + 1, "종류": c.1, "자리": c.0, "확신": c.2})).collect();
    let empty: Vec<Value> = f.cells.iter().filter(|c| c.1 == "빈 곳").map(|c| json!(c.0)).collect();
    let r = |x: f64| (x * 10000.0).round() / 10000.0;
    json!({"격자": [f.cols, f.rows], "칸": list, "빈곳": empty, "칸놓는곳": f.area.map(r), "격자맞음": f.fit, "머리": f.head.is_some(), "꼬리": f.foot.is_some()})
}
/// 칸 목록이 쓸 수 있는 꼴인지 (사람이나 AI가 고쳐 준 것도)
pub fn sound(c: &Value) -> Result<(), String> {
    let g = c["격자"].as_array().map(|a| a.iter().filter_map(|v| v.as_i64()).collect::<Vec<_>>()).unwrap_or_default();
    let (cols, rows) = match g[..] { [a, b] if (1..=48).contains(&a) && (1..=60).contains(&b) => (a, b), _ => return Err("「격자」는 [열 수, 줄 수] 입니다".into()) };
    let l = c["칸"].as_array().filter(|a| !a.is_empty()).ok_or("칸이 하나도 없습니다")?;
    if l.len() > 200 { return Err("칸이 너무 많습니다 (200개까지)".into()); }
    let mut seen = std::collections::HashSet::new();
    for x in l {
        let n = x["번호"].as_i64().unwrap_or(0);
        if n < 1 || !seen.insert(n) { return Err("칸 번호가 없거나 겹칩니다".into()); }
        let a: Vec<i64> = x["자리"].as_array().map(|a| a.iter().filter_map(|v| v.as_i64()).collect()).unwrap_or_default();
        let ok = matches!(a[..], [c, n, r, m] if c >= 0 && n >= 1 && r >= 0 && m >= 1 && c <= cols - n.min(cols) && r <= rows - m.min(rows) && n <= cols && m <= rows);
        if !ok { return Err(format!("{}번 칸의 「자리」가 격자({}열 × {}줄) 밖입니다", n, cols, rows)); }
        if !crate::imgrid::KINDS[..5].contains(&x["종류"].as_str().unwrap_or("")) { return Err(format!("{}번 칸의 「종류」는 그림 · 도면 · 글 · 제목 · 표 가운데 하나입니다", n)); }
    }
    Ok(())
}
fn at(x: &Value) -> [i64; 4] { let g = |i: usize| x["자리"][i].as_i64().unwrap_or(0); [g(0), g(1), g(2), g(3)] }

/// 있는 칸 프리셋 꼴(종류 「쪽」) 그대로. 슬롯은 [종류, 열, 열수, 줄, 줄수]
pub fn preset(c: &Value, id: &str, name: &str) -> Result<Value, String> {
    sound(c)?;
    let name = name.trim();
    if name.is_empty() { return Err("이름을 적어 주세요".into()); }
    if name.chars().count() > 60 { return Err("이름은 60자까지입니다".into()); }
    let slots: Vec<Value> = c["칸"].as_array().into_iter().flatten().map(|x| { let g = at(x); json!([slot_kind(&sv(&x["종류"])), g[0], g[1], g[2], g[3]]) }).collect();
    let p = json!({"PAS칸프리셋": 1, "id": id, "이름": name, "종류": "쪽", "분류": "쪽 레이아웃", "묶음": BUNDLE, "슬롯": slots});
    let e = crate::preset::check(&p);
    if e.is_empty() { Ok(p) } else { Err(e.join(" · ")) }
}

// ───────────────────────── 사람이 고치기 ─────────────────────────
#[derive(Clone, Debug, PartialEq)]
pub struct Item { pub g: [i64; 4], pub kind: String, pub sure: f64 }
pub fn items(c: &Value) -> Vec<Item> { c["칸"].as_array().into_iter().flatten().map(|x| Item { g: at(x), kind: sv(&x["종류"]), sure: x["확신"].as_f64().unwrap_or(1.0) }).collect() }
/// 고친 칸들 → 번호를 다시 붙인 목록
pub fn list(v: &[Item], cols: i64, rows: i64) -> Value {
    let mut v: Vec<&Item> = v.iter().collect();
    v.sort_by_key(|x| (x.g[2], x.g[0]));
    json!({"격자": [cols, rows], "칸": v.iter().enumerate().map(|(i, x)| json!({"번호": i + 1, "종류": x.kind, "자리": x.g, "확신": x.sure})).collect::<Vec<_>>()})
}
/// 칸 하나를 반으로 (across = 좌우로). 새 칸 차례를 돌려줌
pub fn split(v: &mut Vec<Item>, i: usize, across: bool) -> Result<usize, String> {
    let x = v.get_mut(i).ok_or("나눌 칸을 고르세요")?;
    let (a, n) = if across { (0, 1) } else { (2, 3) };
    if x.g[n] < 2 { return Err(if across { "한 열짜리 칸은 좌우로 나눌 수 없습니다" } else { "한 줄짜리 칸은 위아래로 나눌 수 없습니다" }.into()); }
    let half = x.g[n] / 2;
    let mut y = x.clone();
    y.g[a] += half; y.g[n] -= half; x.g[n] = half;
    x.sure = 1.0; y.sure = 1.0;
    v.insert(i + 1, y);
    Ok(i + 1)
}
/// 고른 칸들을 모두 덮는 한 칸으로. 종류는 가장 큰 칸 것. 합친 칸의 차례를 돌려줌
pub fn merge(v: &mut Vec<Item>, pick: &[usize]) -> Result<usize, String> {
    let p: Vec<&Item> = pick.iter().filter_map(|i| v.get(*i)).collect();
    if p.len() < 2 { return Err("Ctrl을 누른 채 칸을 둘 이상 고르세요".into()); }
    let edge = |f: &dyn Fn(&Item) -> i64, big: bool| { let it = p.iter().map(|x| f(x)); (if big { it.max() } else { it.min() }).unwrap_or(0) };
    let (x0, y0, x1, y1) = (edge(&|x| x.g[0], false), edge(&|x| x.g[2], false), edge(&|x| x.g[0] + x.g[1], true), edge(&|x| x.g[2] + x.g[3], true));
    let kind = p.iter().max_by_key(|x| x.g[1] * x.g[3]).map(|x| x.kind.clone()).unwrap_or_default();
    // 덮인 자리에 통째로 든 칸도 함께 합침, 걸친 칸이 있으면 그만둠
    let inside = |x: &Item| x.g[0] >= x0 && x.g[2] >= y0 && x.g[0] + x.g[1] <= x1 && x.g[2] + x.g[3] <= y1;
    let touch = |x: &Item| x.g[0] < x1 && x.g[2] < y1 && x.g[0] + x.g[1] > x0 && x.g[2] + x.g[3] > y0;
    if v.iter().any(|x| touch(x) && !inside(x)) { return Err("다른 칸이 걸쳐 있어 네모 하나로 합칠 수 없습니다. 걸친 칸도 함께 고르세요".into()); }
    v.retain(|x| !inside(x));
    v.push(Item { g: [x0, x1 - x0, y0, y1 - y0], kind, sure: 1.0 });
    Ok(v.len() - 1)
}

// ───────────────────────── 칸 채우기 ─────────────────────────
/// 문서에 있는 그림들 [칸 이름, 설명] (같은 그림을 쓰는 칸은 하나만). pages가 비지 않으면 그 쪽만
pub fn pics(d: &PasDoc, pages: &[usize]) -> Vec<[String; 2]> {
    let mut v: Vec<[String; 2]> = vec![];
    let mut seen = std::collections::HashSet::new();
    for p in 0..d.page_count() {
        if !pages.is_empty() && !pages.contains(&p) { continue; }
        for k in d.page_keys(p) {
            let src = if d.ed()["img"].get(&k).is_some() { d.img_of(&k) } else if d.block(&k).map(|b| b["그림"].is_object()).unwrap_or(false) { Some(k.clone()) } else { None };
            let Some(src) = src else { continue };
            if !seen.insert(src.clone()) { continue; }
            let l: String = d.label(&k).chars().take(40).collect();
            v.push([src, if l.trim().is_empty() { "그림".into() } else { l }]);
        }
    }
    v
}
/// 칸에 들어갈 글자 수 어림 (한글 한 자 = 글자 크기의 0.92배, 줄 간격 1.5)
fn room(c: &Value, x: &Value, g: Option<&Grid>) -> usize {
    let a = at(x);
    let (cols, rows) = (c["격자"][0].as_f64().unwrap_or(12.0), c["격자"][1].as_f64().unwrap_or(24.0));
    let (w, h) = match g { Some(g) => (a[1] as f64 / cols * (g.w - g.ml - g.mr), a[3] as f64 / rows * (g.h - g.mt - g.mb)), None => (a[1] as f64 / cols * 380.0, a[3] as f64 / rows * 233.0) };
    let title = x["종류"] == "제목";
    let em = if title { 16.0 } else { 8.0 } * 0.3528;
    let n = ((w - 3.0).max(em) / (em * 0.92)).floor() * ((h - 6.0).max(em * 1.5) / (em * 1.5)).floor().max(1.0) * 0.85;
    (n as usize).clamp(8, if title { 60 } else { 700 })
}
fn line(c: &Value, x: &Value, g: Option<&Grid>) -> String {
    let (n, k) = (x["번호"].as_i64().unwrap_or(0), sv(&x["종류"]));
    let a = at(x);
    let shape = { let r = (a[1] as f64 * 31.7) / (a[3] as f64 * 9.7).max(0.1); if r > 1.4 { "가로로 김" } else if r < 0.72 { "세로로 김" } else { "네모" } };
    match k.as_str() {
        "그림" | "도면" => format!("{n} {k} ({shape})"),
        "표" => format!("{n} 표"),
        _ => format!("{n} {k} ({}자까지)", room(c, x, g)),
    }
}
/// AI에게 줄 짧은 부탁. only = 다시 물을 칸 번호와 까닭 (비면 모두)
pub fn ask(c: &Value, pics: &[[String; 2]], topic: &str, g: Option<&Grid>, only: &[(i64, String)]) -> String {
    let mut s = String::from(if only.is_empty() { "칸마다 넣을 것을 정해 JSON 하나로만 답하세요. 설명은 쓰지 마세요.\n" } else { "아래 칸만 다시 답하세요. JSON 하나로만 답하고 설명은 쓰지 마세요.\n" });
    s += "답 꼴: {\"1\":{\"그림\":\"그림 이름\"},\"2\":{\"글\":\"넣을 글\"},\"3\":{\"표\":[[\"머리\",\"머리\"],[\"값\",\"값\"]]},\"4\":null}\n";
    s += "그림 · 도면 칸은 그림 목록의 이름을 그대로, 글 · 제목 칸은 글을, 표 칸은 표를 넣습니다. 넣을 것이 없으면 null.\n";
    let topic: String = topic.trim().chars().take(1500).collect();
    if !topic.is_empty() { s += &format!("\n내용:\n{topic}\n"); }
    s += "\n칸:\n";
    let mut pic = false;
    for x in c["칸"].as_array().into_iter().flatten() {
        let n = x["번호"].as_i64().unwrap_or(0);
        let why = only.iter().find(|o| o.0 == n);
        if !only.is_empty() && why.is_none() { continue; }
        pic |= matches!(x["종류"].as_str(), Some("그림" | "도면"));
        s += &line(c, x, g);
        if let Some(w) = why { s += &format!(" — 틀린 까닭: {}", w.1); }
        s.push('\n');
    }
    if pic {
        s += "\n그림 목록 (이름: 설명):\n";
        for p in pics.iter().take(MOST) { s += &format!("{}: {}\n", p[0], p[1]); }
        if pics.is_empty() { s += "(없음 — 그림 칸은 null)\n"; }
    }
    s
}
/// 답 글에서 첫 번째 온전한 { … } 를 꺼냄 (앞뒤 말 · ``` 가 붙어도)
pub fn read(text: &str) -> Result<Value, String> {
    let b = text.as_bytes();
    for (i, _) in text.match_indices('{').take(40) {
        let (mut deep, mut quote, mut slash) = (0i32, false, false);
        for (j, c) in b.iter().enumerate().skip(i) {
            if quote { if slash { slash = false; } else if *c == b'\\' { slash = true; } else if *c == b'"' { quote = false; } continue; }
            match c { b'"' => quote = true, b'{' => deep += 1, b'}' => { deep -= 1; if deep == 0 { if let Some(Ok(v)) = text.get(i..=j).map(serde_json::from_str::<Value>) { return Ok(v); } break; } } _ => {} }
        }
    }
    Err("답에서 JSON을 찾지 못했습니다".into())
}
pub struct Checked { pub kept: Map<String, Value>, pub bad: Vec<(i64, String)>, pub notes: Vec<String> }
/// 답 검사. kept = 앞에서 이미 맞은 칸들(다시 묻지 않음)
pub fn check(c: &Value, answer: &Value, kept: &Value, pics: &[[String; 2]], g: Option<&Grid>) -> Checked {
    let list = c["칸"].as_array().cloned().unwrap_or_default();
    let mut out = Checked { kept: Map::new(), bad: vec![], notes: vec![] };
    // {"칸":{…}} · [{"번호":1,…}] 로 답해도 받음
    let mut ans = Map::new();
    match answer {
        Value::Object(o) => { let o = o.get("칸").and_then(|v| v.as_object()).unwrap_or(o); for (k, v) in o { ans.insert(k.trim().trim_end_matches('번').to_string(), v.clone()); } }
        Value::Array(a) => for v in a { if let Some(n) = v["번호"].as_i64() { ans.insert(n.to_string(), v.clone()); } },
        _ => {}
    }
    for k in ans.keys() { if !list.iter().any(|x| x["번호"].as_i64().map(|n| n.to_string()) == Some(k.clone())) { out.notes.push(format!("없는 칸 번호 「{}」은(는) 뺐습니다", k.chars().take(20).collect::<String>())); } }
    let mut used: Vec<String> = vec![];
    // 앞에서 맞은 칸도 다시 살핌 (밖에서 온 값이므로)
    for (old, x) in [true, false].iter().flat_map(|o| list.iter().map(move |x| (*o, x))) {
        let n = x["번호"].as_i64().unwrap_or(0);
        let key = n.to_string();
        if out.kept.contains_key(&key) { continue; }
        let v = if old { kept.get(&key) } else { ans.get(&key) };
        let Some(v) = v else { if !old { out.bad.push((n, "답이 없음".into())); } continue };
        match one(c, x, v, pics, &used, g) {
            Ok(v) => { if let Some(p) = v["그림"].as_str() { used.push(p.to_string()); } out.kept.insert(key, v); }
            Err(e) => if !old { out.bad.push((n, e)); },
        }
    }
    out
}
fn one(c: &Value, x: &Value, v: &Value, pics: &[[String; 2]], used: &[String], g: Option<&Grid>) -> Result<Value, String> {
    if v.is_null() { return Ok(Value::Null); }
    let k = sv(&x["종류"]);
    let has = |f: &str| v.get(f).map(|x| !x.is_null()).unwrap_or(false);
    match k.as_str() {
        "그림" | "도면" => {
            let p = v["그림"].as_str().or(v.as_str()).ok_or("그림 칸에는 {\"그림\":\"이름\"}")?.trim();
            // 「이름: 설명」을 통째로 적은 것은 이름만
            let hit = pics.iter().find(|q| q[0] == p).or_else(|| pics.iter().find(|q| p.split_once(':').map(|s| s.0.trim() == q[0]).unwrap_or(false)));
            let Some(hit) = hit else { return Err(format!("「{}」은(는) 그림 목록에 없는 이름", p.chars().take(30).collect::<String>())) };
            if used.contains(&hit[0]) && pics.iter().any(|q| !used.contains(&q[0])) { return Err(format!("「{}」은(는) 다른 칸에서 이미 씀. 다른 그림을", hit[0])); }
            Ok(json!({"그림": hit[0]}))
        }
        "표" => {
            let t = v["표"].as_array().or(v.as_array()).ok_or("표 칸에는 {\"표\":[[\"머리\"],[\"값\"]]}")?;
            let w = t.first().and_then(|r| r.as_array()).map(|r| r.len()).unwrap_or(0);
            if t.len() < 2 || w == 0 { return Err("표는 머리 줄과 값 줄이 있어야 함".into()); }
            if t.len() > 40 || w > 12 { return Err("표가 너무 큼 (40줄 · 12열까지)".into()); }
            if t.iter().any(|r| r.as_array().map(|r| r.len() != w || r.iter().any(|x| !(x.is_string() || x.is_number() || x.is_null()))).unwrap_or(true)) { return Err(format!("표의 모든 줄이 {}칸이어야 함", w)); }
            let text = |x: &Value| match x { Value::String(s) => s.clone(), Value::Null => String::new(), o => o.to_string() };
            Ok(json!({"표": t.iter().map(|r| r.as_array().into_iter().flatten().map(text).collect::<Vec<_>>()).collect::<Vec<_>>()}))
        }
        _ => {
            if has("그림") && !has("글") { return Err("글 칸인데 그림을 넣음. {\"글\":\"…\"}".into()); }
            let t = v["글"].as_str().or(v.as_str()).ok_or("글 칸에는 {\"글\":\"…\"}")?.trim();
            if t.is_empty() { return Err("글이 비어 있음 (넣을 것이 없으면 null)".into()); }
            let (n, most) = (t.chars().count(), room(c, x, g));
            if n > most + most / 10 + 2 { return Err(format!("{}자라 넘침. {}자까지", n, most)); }
            Ok(json!({"글": t}))
        }
    }
}
/// 맞은 답 → 명령 목록. mark = 이 묶음의 이름표 앞말 (겹치지 않게)
pub fn commands(c: &Value, kept: &Map<String, Value>, page: usize, g: Option<&Grid>, mark: &str) -> Result<Vec<Value>, String> {
    sound(c)?;
    let (cols, rows) = (c["격자"][0].as_i64().unwrap_or(12), c["격자"][1].as_i64().unwrap_or(24));
    let (gc, gr) = g.map(|g| (g.cols, g.rows)).unwrap_or((cols, rows));
    // 나눈 격자가 문서 격자와 다르면 비율로 옮김
    let to = |a: i64, n: i64, from: i64, into: i64| { let p = ((a as f64 / from as f64) * into as f64).round() as i64; let q = (((a + n) as f64 / from as f64) * into as f64).round() as i64; let p = p.clamp(0, into - 1); (p, (q - p).clamp(1, into - p)) };
    let mut out = vec![];
    for x in c["칸"].as_array().into_iter().flatten() {
        let (n, k, a) = (x["번호"].as_i64().unwrap_or(0), sv(&x["종류"]), at(x));
        let ((c0, w), (r0, h)) = (to(a[0], a[1], cols, gc), to(a[2], a[3], rows, gr));
        let tag = format!("{mark}-{n}");
        out.push(json!({"명령": "칸.넣기", "쪽": page, "종류": slot_kind(&k), "자리": [c0, w, r0, h], "이름표": tag}));
        let v = kept.get(&n.to_string()).unwrap_or(&Value::Null);
        if let Some(p) = v["그림"].as_str() { out.push(json!({"명령": "칸.그림", "칸": tag, "그림": p})); }
        if let Some(t) = v["글"].as_str() { out.push(json!({"명령": "칸.글", "칸": tag, "글": t})); if k == "제목" { out.push(json!({"명령": "칸.꾸밈", "칸": tag, "값": {"fs": 16, "fw": true}})); } }
        if v["표"].is_array() { out.push(json!({"명령": "표.붙여넣기", "칸": tag, "표": v["표"]})); }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c() -> Value { json!({"격자": [12, 24], "칸": [{"번호": 1, "종류": "그림", "자리": [0, 6, 0, 12]}, {"번호": 2, "종류": "그림", "자리": [6, 6, 0, 12]}, {"번호": 3, "종류": "글", "자리": [0, 6, 12, 4]}, {"번호": 4, "종류": "표", "자리": [6, 6, 12, 12]}]}) }
    fn p() -> Vec<[String; 2]> { vec![["1_0".into(), "조감도".into()], ["2_1".into(), "평면".into()]] }
    #[test]
    fn only_wrong_cells_again() {
        let a = read("네, 여기 있습니다.\n```json\n{\"1\":{\"그림\":\"1_0\"},\"2\":{\"그림\":\"없는것\"},\"3\":{\"글\":\"짧은 글 {괄호}\"},\"9\":null}\n```").unwrap();
        let r = check(&c(), &a, &Value::Null, &p(), None);
        assert_eq!(r.bad.iter().map(|b| b.0).collect::<Vec<_>>(), [2, 4]);
        assert_eq!(r.notes.len(), 1);
        let s = ask(&c(), &p(), "", None, &r.bad);
        assert!(s.contains("\n2 그림") && s.contains("\n4 표") && !s.contains("\n1 그림") && !s.contains("\n3 글"), "{}", s);
        let r2 = check(&c(), &json!({"2": {"그림": "2_1: 평면"}, "4": {"표": [["가", "나"], ["1", 2]]}}), &Value::Object(r.kept), &p(), None);
        assert!(r2.bad.is_empty(), "{:?}", r2.bad);
        let l = commands(&c(), &r2.kept, 0, None, "나눔").unwrap();
        assert_eq!(l.iter().filter(|x| x["명령"] == "칸.넣기").count(), 4);
        assert!(l.iter().any(|x| x["명령"] == "표.붙여넣기" && x["표"][1][1] == "2"));
    }
    #[test]
    fn says_why() {
        let long = "가".repeat(3000);
        let r = check(&c(), &json!({"1": {"그림": "1_0"}, "2": {"그림": "1_0"}, "3": {"글": long}, "4": {"표": [["가", "나"], ["1"]]}}), &Value::Null, &p(), None);
        let w = |n: i64| r.bad.iter().find(|b| b.0 == n).map(|b| b.1.clone()).unwrap_or_default();
        assert!(w(1).is_empty() && w(2).contains("이미 씀") && w(3).contains("넘침") && w(4).contains("모든 줄"), "{:?}", r.bad);
        assert!(read("답이 없습니다").is_err() && read("{\"1\": {").is_err());
    }
    #[test]
    fn cut_and_join() {
        let mut v = items(&c());
        assert_eq!(split(&mut v, 0, true), Ok(1));
        assert_eq!((v[0].g, v[1].g), ([0, 3, 0, 12], [3, 3, 0, 12]));
        assert!(split(&mut vec![Item { g: [0, 1, 0, 1], kind: "글".into(), sure: 1.0 }], 0, false).is_err());
        assert!(merge(&mut v, &[0]).is_err());
        let it = |g| Item { g, kind: "글".into(), sure: 1.0 };
        assert!(merge(&mut vec![it([0, 4, 0, 4]), it([4, 4, 0, 4]), it([2, 4, 2, 6])], &[0, 1]).is_err()); // 걸친 칸
        let i = merge(&mut v, &[0, 1]).unwrap();
        assert_eq!((v.len(), v[i].g), (4, [0, 6, 0, 12]));
        assert!(sound(&list(&v, 12, 24)).is_ok());
    }
    #[test]
    fn preset_shape() {
        let q = preset(&c(), "img-1", " 두 그림 ").unwrap();
        assert_eq!(q["종류"], "쪽"); assert_eq!(q["슬롯"][3], json!(["tbl", 6, 6, 12, 12])); assert_eq!(q["이름"], "두 그림");
        assert!(preset(&c(), "a", " ").is_err());
        let mut bad = c(); bad["칸"][0]["자리"] = json!([10, 6, 0, 1]); assert!(sound(&bad).is_err());
        bad["칸"][0]["자리"] = json!([i64::MAX, 1, 0, 1]); assert!(sound(&bad).is_err());
    }
}
