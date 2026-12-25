//! 칸 프리셋 — 참고 레이아웃(PDF)에서 뽑은 「디자인 조각」을 수치로 적은 틀.
//!
//! 프리셋 파일 하나 = 레이아웃 하나(`06\칸프리셋\레이아웃\<묶음>\<이름>.json`),
//! 그 파일들을 잇는 것은 `06\칸프리셋\목록.json` 한 줄씩.
//!
//! 종류
//! - `칸`    : 칸 하나 안을 나누는 틀(복합 칸). 「값」(열 수 · 머리 높이 · 색 …)을 바꾸면 안이 다시 나뉨.
//! - `칸묶음`: 쪽 격자 위 여러 칸 묶음(옛 칸 견본).  `슬롯` = [[종류, 열, 너비, 줄, 높이], …]
//! - `쪽`    : 쪽 하나 전체(옛 쪽 레이아웃).          `슬롯` 같은 꼴
//!
//! 「틀」 문법 (종류 `칸`)
//! ```text
//! 틀   = {"세로": [항목…]} | {"가로": [항목…]}
//! 항목 = {"크기": 수 | "값이름",          // 나눌 때 몫(기본 1). 값이름이면 그 값을 몫으로
//!         "반복": "값이름",               // 그 값만큼 되풀이 (없으면 한 번)
//!         "있으면": "값이름",             // 켬/끔 값이 켜졌을 때만
//!         "사이": 항목,                   // 되풀이 사이에 끼우는 것 (화살표 등)
//!         "칸": 부분 | "틀": 틀}
//! 부분 = {"k": img|dwg|txt|tbl|acc|bar|cap|num|arr|kpi|gap,
//!         "label": "…", "text": "… {n} …", "bg": "#hex"|"@값", "fg", "fs", "al", "b", "rad", "bd"}
//! ```
//! 글 안의 `{n}` = 가장 안쪽 되풀이 번호(1부터), `{nn}` = 01, `{N}` = 바깥 되풀이 번호, `{A}` = A·B·C.
use serde_json::{json, Map, Value};

pub const KINDS: [&str; 11] = ["img", "dwg", "txt", "tbl", "acc", "bar", "cap", "num", "arr", "kpi", "gap"];
/// 머리 틀 부분: 대제목 · 작은 줄(이름 · 경로) · 쪽 이름 · 칩(PROJECT n 같은 꼬리표) · 쪽번호 · 색 띠 · 고정 글
pub const HEAD_WHAT: [&str; 7] = ["글", "부", "쪽", "칩", "번호", "띠", "글자"];
pub const STYLE_KEYS: [&str; 11] = ["bg", "fg", "fs", "al", "b", "rad", "bd", "dir", "va", "wr", "lh"];
/// 조각(복합 칸 안 작은 칸)마다 사용자가 따로 정하는 것 — 부분의 "my"에 담김 (v2.6.5)
/// 보임(조각 전체) · 이름(이름 글씨) · 띠(이름 앞 ■) · va(글 시작 위|가운데|아래) · al(가로 왼쪽|가운데|오른쪽)
/// wr(줄바꿈 자동|낱말|글자|안함) · lh(줄 간격 배수) · fs(글자 pt)
pub const PART_KEYS: [&str; 13] = ["보임", "이름", "띠", "va", "al", "wr", "lh", "fs", "fit", "px", "py", "zm", "rot"];
/// v2.6.13 그림 조각 맞춤: 채움(꽉 채움) · 좌우(너비 맞춤 → 세로 위치) · 상하(높이 맞춤 → 가로 위치) · 다보임 · 직접(크기 · 위치 자유)
pub const PART_FITS: [&str; 5] = ["채움", "좌우", "상하", "다보임", "직접"];
/// 그림 조각 안 그림 자리 — 칸 안 자리(bw × bh mm)에 비율 ar(너비/높이) 그림을 fit · 위치(px · py 0~100) · 크기(zm %)로.
/// 돌려줌 = [왼쪽, 위, 너비, 높이] (안 자리 대비 0~1). 채움은 빈틈이 생기지 않게 크기 100% 아래로 줄이지 않음
pub fn part_img_box(fit: &str, ar: f64, bw: f64, bh: f64, px: f64, py: f64, zm: f64) -> [f64; 4] {
    let (bw, bh, ar) = (bw.max(0.1), bh.max(0.1), if ar > 0.0 { ar } else { 1.0 });
    let w0 = match fit { "좌우" => bw, "상하" => bh * ar, "다보임" => bw.min(bh * ar), _ => bw.max(bh * ar) };
    let z = if fit == "채움" { zm.max(100.0) } else { zm } / 100.0;
    let (w, h) = (w0 * z, w0 * z / ar);
    let (px, py) = ((px / 100.0).clamp(0.0, 1.0), (py / 100.0).clamp(0.0, 1.0));
    [(bw - w) * px / bw, (bh - h) * py / bh, w / bw, h / bh]
}
/// 조각 종류 이름 (화면 · CLI 공통)
pub fn kind_name(k: &str) -> &'static str {
    match k { "img" => "그림", "dwg" => "도면", "txt" => "글", "tbl" => "표", "acc" => "강조", "bar" => "띠", "cap" => "설명", "num" => "번호", "arr" => "화살표", "kpi" => "수치", "role" => "역할", _ => "칸" }
}
/// 그림을 받는 조각인지 (그림 · 도면)
pub fn takes_image(k: &str) -> bool { matches!(k, "img" | "dwg") }
/// 「조각」 고르기 → 부분 번호들. 수(0부터) · [수…] · "모두" · 종류(txt|글|img|그림…)
pub fn part_targets(d: &Value, sel: &Value) -> Result<Vec<usize>, String> {
    let ps = d["칸"].as_array().cloned().unwrap_or_default();
    if ps.is_empty() { return Err("이 칸 안에 나눈 조각이 없습니다".into()); }
    let one = |v: &Value| -> Result<usize, String> {
        let i = v.as_u64().ok_or("조각 번호는 0부터의 수")? as usize;
        if i >= ps.len() { return Err(format!("조각 {}번이 없습니다 (0~{})", i, ps.len() - 1)); }
        Ok(i)
    };
    match sel {
        Value::Null => Ok((0..ps.len()).collect()),
        Value::Number(_) => Ok(vec![one(sel)?]),
        Value::Array(a) => a.iter().map(one).collect(),
        Value::String(t) => {
            let t = t.trim();
            if t.is_empty() || t == "모두" || t == "all" { return Ok((0..ps.len()).collect()); }
            if let Ok(i) = t.parse::<usize>() { return Ok(vec![one(&json!(i))?]); }
            let v: Vec<usize> = ps.iter().enumerate().filter(|(_, p)| { let k = s(&p["k"]); k == t || kind_name(&k) == t }).map(|(i, _)| i).collect();
            if v.is_empty() { Err(format!("「{}」 종류의 조각이 없습니다", t)) } else { Ok(v) }
        }
        _ => Err("「조각」은 번호 · 번호 목록 · \"모두\" · 종류 이름".into()),
    }
}
/// 조각 설정 값 하나 검사 · 다듬기 (null = 지움)
pub fn part_val(key: &str, v: &Value) -> Result<Value, String> {
    if v.is_null() { return Ok(Value::Null); }
    let pick = |opts: &[&str]| -> Result<Value, String> { let t = s(v); if opts.contains(&t.as_str()) { Ok(json!(t)) } else { Err(format!("{}은(는) {} 가운데 하나", key, opts.join(" · "))) } };
    match key {
        "보임" | "이름" | "띠" => v.as_bool().map(|b| json!(b)).ok_or(format!("{}은(는) true/false", key)),
        "va" => pick(&["위", "가운데", "아래"]),
        "al" => pick(&["왼쪽", "가운데", "오른쪽"]),
        "wr" => pick(&["자동", "낱말", "글자", "안함"]),
        "lh" => v.as_f64().filter(|x| (0.8..=3.0).contains(x)).map(|x| json!((x * 100.0).round() / 100.0)).ok_or("lh(줄 간격)는 0.8~3.0".into()),
        "fs" => v.as_f64().filter(|x| (3.0..=40.0).contains(x)).map(|x| json!((x * 10.0).round() / 10.0)).ok_or("fs(글자 pt)는 3~40".into()),
        "fit" => pick(&PART_FITS),
        "px" | "py" => v.as_f64().filter(|x| (0.0..=100.0).contains(x)).map(|x| json!((x * 10.0).round() / 10.0)).ok_or(format!("{}(그림 위치 %)는 0~100", key)),
        "rot" => v.as_i64().filter(|x| [0, 90, 180, 270].contains(x)).map(|x| if x == 0 { Value::Null } else { json!(x) }).ok_or("rot(그림 돌림, 시계 방향 도)는 0 · 90 · 180 · 270".into()),
        "zm" => v.as_f64().filter(|x| (20.0..=400.0).contains(x)).map(|x| json!(x.round())).ok_or("zm(그림 크기 %)는 20~400".into()),
        _ => Err(format!("모르는 조각 설정 「{}」 — {} 중 하나", key, PART_KEYS.join(" · "))),
    }
}
/// 조각들에 설정 넣기 — vals = {키: 값|null}. 바꾼 조각 수
pub fn part_set(d: &mut Value, targets: &[usize], vals: &Value) -> Result<usize, String> {
    let o = vals.as_object().ok_or("「값」은 {키: 값} 꼴")?;
    let mut clean = vec![];
    for (k, v) in o { clean.push((k.clone(), part_val(k, v)?)); }
    let ps = d["칸"].as_array_mut().ok_or("이 칸 안에 나눈 조각이 없습니다")?;
    for &i in targets {
        let Some(p) = ps.get_mut(i) else { continue };
        let mut my = p["my"].as_object().cloned().unwrap_or_default();
        for (k, v) in &clean { if v.is_null() { my.remove(k); } else { my.insert(k.clone(), v.clone()); } }
        if my.is_empty() { if let Some(po) = p.as_object_mut() { po.remove("my"); } } else { p["my"] = Value::Object(my); }
    }
    Ok(targets.len())
}
/// 조각에 그림 넣기 — j가 없으면 (x,y 비율로) 그 자리 조각, 그것도 아니면 첫 빈 그림 · 도면 조각. 넣은 조각 번호
pub fn part_put_image(d: &mut Value, j: Option<usize>, src: &str) -> Option<usize> {
    let ps = d["칸"].as_array_mut()?;
    let j = j.filter(|&j| j < ps.len()).or_else(|| ps.iter().position(|p| takes_image(&s(&p["k"])) && p["src"].is_null() && p["그림"].is_null()))
        .or_else(|| ps.iter().position(|p| takes_image(&s(&p["k"]))))?;
    ps[j]["src"] = json!(src);
    if let Some(o) = ps[j].as_object_mut() { o.remove("그림"); }
    Some(j)
}

// ───────── v2.6.8 칸 안 줄 · 열 (조각 크기를 mm 고정 · 비율 · 남은 자리로) ─────────
/// 복합 칸 안의 가로 경계로 나뉜 띠 = 「줄」, 세로 경계로 나뉜 띠 = 「열」.
/// d["줄"] / d["열"] = [{"방식": "비율"|"mm"|"채움", "값": 수}] — 위→아래 / 왼→오 띠마다 하나.
/// 비율 = 칸 전체 길이의 %(합이 100이면 그대로), mm = 고정 길이, 채움 = 남은 자리를 나눠 가짐.
/// 띠 수가 지금 나눔과 다르면(조각을 새로 그림) 적어 둔 값은 쓰지 않음 — 처음 비율 그대로.
pub const TRACK_MODES: [&str; 3] = ["비율", "mm", "채움"];
/// 경계(0~1) 목록 — 조각들의 위 · 아래 끝(ax='y') 또는 왼 · 오른 끝(ax='x')
pub fn cuts(d: &Value, ax: char) -> Vec<f64> {
    let (a, b) = if ax == 'x' { ("x", "w") } else { ("y", "h") };
    let mut v: Vec<f64> = vec![0.0, 1.0];
    for p in d["칸"].as_array().map(|x| x.as_slice()).unwrap_or(&[]) {
        let s0 = p[a].as_f64().unwrap_or(0.0); let s1 = s0 + p[b].as_f64().unwrap_or(0.0);
        v.push(s0.clamp(0.0, 1.0)); v.push(s1.clamp(0.0, 1.0));
    }
    v.sort_by(|x, y| x.partial_cmp(y).unwrap());
    let mut out: Vec<f64> = vec![];
    for x in v { if out.last().map(|l| (x - l).abs() > 0.002).unwrap_or(true) { out.push(x); } }
    if let Some(l) = out.last_mut() { *l = 1.0; }
    out
}
fn track_key(ax: char) -> &'static str { if ax == 'x' { "열" } else { "줄" } }
/// 띠마다 적어 둔 방식 · 값 (띠 수가 맞을 때만)
pub fn track_specs(d: &Value, ax: char) -> Option<Vec<(String, f64)>> {
    let n = cuts(d, ax).len().saturating_sub(1);
    let a = d[track_key(ax)].as_array()?;
    if a.len() != n || n == 0 { return None; }
    Some(a.iter().map(|t| (t["방식"].as_str().unwrap_or("비율").to_string(), t["값"].as_f64().unwrap_or(0.0))).collect())
}
/// 경계를 길이 len(mm)에 맞춰 다시 셈
pub fn solve_cuts(c: &[f64], specs: &[(String, f64)], len: f64) -> Vec<f64> {
    let n = c.len().saturating_sub(1);
    if n == 0 || specs.len() != n || len <= 0.0 { return c.to_vec(); }
    let cur: Vec<f64> = (0..n).map(|i| (c[i + 1] - c[i]) * len).collect();
    let mut sz = vec![0.0; n];
    let mut fixed = 0.0;
    let mut fill_w = 0.0;
    for i in 0..n {
        match specs[i].0.as_str() {
            "mm" => { sz[i] = specs[i].1.max(0.5); fixed += sz[i]; }
            "채움" => { fill_w += cur[i].max(0.5); }
            _ => { sz[i] = (specs[i].1 / 100.0 * len).max(0.5); fixed += sz[i]; }
        }
    }
    let rest = len - fixed;
    if fill_w > 0.0 {
        let room = rest.max(n as f64 * 0.5);
        for i in 0..n { if specs[i].0 == "채움" { sz[i] = room * cur[i].max(0.5) / fill_w; } }
        if rest < 0.0 { // 고정 길이가 칸보다 길면 모두 같은 몫으로 줄임
            let tot: f64 = sz.iter().sum();
            for x in sz.iter_mut() { *x *= len / tot; }
        }
    } else {
        // 채움이 없으면 비율 띠가 남은 것을 나눠 가짐 (없으면 모두)
        let pct: f64 = (0..n).filter(|&i| specs[i].0 == "비율").map(|i| sz[i]).sum();
        let mm: f64 = fixed - pct;
        if pct > 0.0 && len - mm > 0.0 { for i in 0..n { if specs[i].0 == "비율" { sz[i] *= (len - mm) / pct; } } }
        else { let tot: f64 = sz.iter().sum(); for x in sz.iter_mut() { *x *= len / tot.max(0.001); } }
    }
    let mut out = vec![0.0];
    let mut acc = 0.0;
    for x in &sz { acc += x; out.push((acc / len).min(1.0)); }
    if let Some(l) = out.last_mut() { *l = 1.0; }
    out
}
fn remap(v: f64, from: &[f64], to: &[f64]) -> f64 {
    if from.len() != to.len() { return v; }
    if let Some(i) = from.iter().position(|c| (c - v).abs() <= 0.002) { return to[i]; }
    // 경계 사이(있을 일은 거의 없음): 앞뒤 경계 사이 비율 그대로
    for i in 0..from.len().saturating_sub(1) { if v > from[i] && v < from[i + 1] { return to[i] + (v - from[i]) / (from[i + 1] - from[i]) * (to[i + 1] - to[i]); } }
    v
}
/// 칸 크기(w · h mm)에 맞춘 조각 자리 [x, y, w, h] (0~1) — 줄 · 열 값이 없으면 적어 둔 자리 그대로
pub fn resolve_parts(d: &Value, w: f64, h: f64) -> Vec<[f64; 4]> {
    let ps = d["칸"].as_array().cloned().unwrap_or_default();
    let (cy, cx) = (cuts(d, 'y'), cuts(d, 'x'));
    let ny = track_specs(d, 'y').map(|s| solve_cuts(&cy, &s, h)).unwrap_or_else(|| cy.clone());
    let nx = track_specs(d, 'x').map(|s| solve_cuts(&cx, &s, w)).unwrap_or_else(|| cx.clone());
    ps.iter().map(|p| {
        let (x0, y0) = (p["x"].as_f64().unwrap_or(0.0), p["y"].as_f64().unwrap_or(0.0));
        let (x1, y1) = (x0 + p["w"].as_f64().unwrap_or(0.0), y0 + p["h"].as_f64().unwrap_or(0.0));
        let (a0, a1, b0, b1) = (remap(x0, &cx, &nx), remap(x1, &cx, &nx), remap(y0, &cy, &ny), remap(y1, &cy, &ny));
        [a0, b0, (a1 - a0).max(0.0), (b1 - b0).max(0.0)]
    }).collect()
}
/// 줄 · 열 값 검사 — 띠 수가 지금 나눔과 같아야 함
pub fn track_check(d: &Value, ax: char, v: &Value) -> Result<Value, String> {
    if v.is_null() { return Ok(Value::Null); }
    let n = cuts(d, ax).len().saturating_sub(1);
    let a = v.as_array().ok_or(format!("{}은(는) [{{\"방식\":\"비율|mm|채움\",\"값\":수}}, …] 꼴", track_key(ax)))?;
    if a.len() != n { return Err(format!("이 칸은 {} {}개로 나뉘어 있습니다 ({}개를 줌)", track_key(ax), n, a.len())); }
    let mut out = vec![];
    for (i, t) in a.iter().enumerate() {
        let m = t["방식"].as_str().unwrap_or("");
        if !TRACK_MODES.contains(&m) { return Err(format!("{} {}번째 방식은 비율 · mm · 채움 가운데 하나", track_key(ax), i + 1)); }
        let val = t["값"].as_f64().unwrap_or(0.0);
        if m == "mm" && !(0.5..=400.0).contains(&val) { return Err(format!("{} {}번째 mm 값은 0.5~400", track_key(ax), i + 1)); }
        if m == "비율" && !(0.5..=100.0).contains(&val) { return Err(format!("{} {}번째 비율은 0.5~100", track_key(ax), i + 1)); }
        out.push(json!({"방식": m, "값": (val * 100.0).round() / 100.0}));
    }
    Ok(Value::Array(out))
}

fn s(v: &Value) -> String { v.as_str().map(|x| x.to_string()).unwrap_or_else(|| if v.is_null() { String::new() } else { v.to_string() }) }

/// 프리셋 「값」 정의의 기본값들 → {키: 값}
pub fn defaults(p: &Value) -> Map<String, Value> {
    let mut m = Map::new();
    for d in p["값"].as_array().cloned().unwrap_or_default() {
        let k = s(&d["키"]);
        if !k.is_empty() { m.insert(k, d["기본"].clone()); }
    }
    m
}

/// 받은 값을 정의의 범위에 맞춤 (수는 최소~최대, 모르는 키는 버림)
pub fn clamp_vals(p: &Value, given: &Value) -> Map<String, Value> {
    let mut m = defaults(p);
    for d in p["값"].as_array().cloned().unwrap_or_default() {
        let k = s(&d["키"]);
        let Some(v) = given.get(&k) else { continue };
        let kind = s(&d["종류"]);
        let nv = match kind.as_str() {
            "수" | "비율" => {
                let Some(mut x) = v.as_f64().or_else(|| v.as_str().and_then(|t| t.trim().parse().ok())) else { continue };
                if let Some(lo) = d["최소"].as_f64() { x = x.max(lo); }
                if let Some(hi) = d["최대"].as_f64() { x = x.min(hi); }
                if kind == "수" { json!(x.round() as i64) } else { json!((x * 10.0).round() / 10.0) }
            }
            "켬" => json!(v.as_bool().unwrap_or_else(|| matches!(s(v).as_str(), "true" | "1" | "켬" | "예"))),
            _ => json!(s(v)),
        };
        m.insert(k, nv);
    }
    m
}

fn num_of(v: &Value, vals: &Map<String, Value>) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(1.0),
        Value::String(t) => t.trim().parse().ok().or_else(|| vals.get(t.trim()).and_then(|x| x.as_f64())).unwrap_or(1.0),
        _ => 1.0,
    }
}
fn count_of(v: &Value, vals: &Map<String, Value>) -> usize {
    match v {
        Value::Null => 1,
        Value::Number(n) => n.as_f64().unwrap_or(1.0).clamp(0.0, 100.0) as usize,
        Value::String(t) => t.trim().parse::<f64>().ok().or_else(|| vals.get(t.trim()).and_then(|x| x.as_f64())).unwrap_or(1.0).clamp(0.0, 100.0) as usize,
        _ => 1,
    }
}
fn on(v: &Value, vals: &Map<String, Value>) -> bool {
    match v {
        Value::Null => true,
        Value::String(t) => { let (neg, key) = match t.strip_prefix('!') { Some(k) => (true, k), None => (false, t.as_str()) }; vals.get(key).and_then(|x| x.as_bool()).unwrap_or(true) != neg }
        Value::Bool(b) => *b,
        _ => true,
    }
}
fn letter(i: usize) -> String { char::from_u32('A' as u32 + (i % 26) as u32).map(|c| c.to_string()).unwrap_or_default() }
fn fill(t: &str, idx: &[usize]) -> String {
    let n = idx.last().map(|x| x + 1).unwrap_or(1);
    let big = if idx.len() >= 2 { idx[idx.len() - 2] + 1 } else { 1 };
    t.replace("{nn}", &format!("{:02}", n)).replace("{n}", &n.to_string()).replace("{N}", &big.to_string()).replace("{A}", &letter(n - 1))
}
fn style_val(v: &Value, vals: &Map<String, Value>) -> Value {
    if let Some(t) = v.as_str() { if let Some(k) = t.strip_prefix('@') { return vals.get(k).cloned().unwrap_or(Value::Null); } }
    v.clone()
}

struct Ctx<'a> { vals: &'a Map<String, Value>, out: Vec<Value> }

fn lay(node: &Value, x: f64, y: f64, w: f64, h: f64, path: &str, idx: &[usize], c: &mut Ctx) {
    let (dir, items) = if let Some(a) = node["세로"].as_array() { (1, a) } else if let Some(a) = node["가로"].as_array() { (0, a) } else { return };
    // 펼치기: (몫, 항목, 경로, 번호들)
    let mut flat: Vec<(f64, &Value, String, Vec<usize>)> = vec![];
    for (i, it) in items.iter().enumerate() {
        if !on(&it["있으면"], c.vals) { continue; }
        let reps = if it.get("반복").is_some() { count_of(&it["반복"], c.vals) } else { 1 };
        let rep = it.get("반복").is_some();
        for r in 0..reps {
            if r > 0 { if let Some(sp) = it.get("사이") { if on(&sp["있으면"], c.vals) { flat.push((num_of(sp.get("크기").unwrap_or(&json!(1)), c.vals), sp, format!("{}{}.s{}", path, i, r), idx.to_vec())); } } }
            let mut ix = idx.to_vec();
            if rep { ix.push(r); }
            let p = if rep { format!("{}{}.{}", path, i, r) } else { format!("{}{}", path, i) };
            flat.push((num_of(it.get("크기").unwrap_or(&json!(1)), c.vals), it, p, ix));
        }
    }
    let tot: f64 = flat.iter().map(|f| f.0.max(0.0)).sum();
    if tot <= 0.0 { return; }
    let mut at = 0.0;
    for (wt, it, p, ix) in flat {
        let frac = wt.max(0.0) / tot;
        let (cx, cy, cw, ch) = if dir == 0 { (x + w * at, y, w * frac, h) } else { (x, y + h * at, w, h * frac) };
        at += frac;
        if let Some(sub) = it.get("틀") { lay(sub, cx, cy, cw, ch, &format!("{}/", p), &ix, c); }
        else if let Some(pt) = it.get("칸") { part(pt, cx, cy, cw, ch, &p, &ix, c); }
    }
}
fn part(pt: &Value, x: f64, y: f64, w: f64, h: f64, id: &str, idx: &[usize], c: &mut Ctx) {
    let k = s(&pt["k"]);
    if k == "gap" || k.is_empty() || c.out.len() >= 400 { return; }
    let r4 = |v: f64| (v * 10000.0).round() / 10000.0;
    let mut o = json!({"id": id, "k": k, "x": r4(x), "y": r4(y), "w": r4(w), "h": r4(h),
        "label": fill(&s(&pt["label"]), idx), "text": fill(&s(&pt["text"]), idx)});
    let mut st = Map::new();
    for key in STYLE_KEYS { if let Some(v) = pt.get(key) { let v = style_val(v, c.vals); if !v.is_null() { st.insert(key.into(), v); } } }
    if !st.is_empty() { o["st"] = Value::Object(st); }
    c.out.push(o);
}

/// 프리셋 + 값 → 복합 칸의 부분 칸 목록 (x · y · w · h는 칸 안 비율 0~1)
pub fn expand(p: &Value, vals: &Map<String, Value>) -> Vec<Value> {
    let mut c = Ctx { vals, out: vec![] };
    lay(&p["틀"], 0.0, 0.0, 1.0, 1.0, "", &[], &mut c);
    c.out
}

/// v2.6.12 — 작가님 2026-12-20 「머리띠 높이랑, 설명띠 높이도 … 비율로 지정할수 있었으면」
/// 틀 안의 모든 「세로」 줄에서 크기가 수로 박힌 띠 · 글 · 그림 줄마다 「○○ 높이」 값을 저절로 더함
/// (맨 바깥 세로 줄은 묶음 줄도). 되풀이되는 카드 안의 줄은 하나의 값으로 모든 카드가 함께 바뀜.
/// 프리셋 파일은 그대로 두고, 값 키는 「자동:길」. 값이 없으면 원래 수 그대로라 옛 문서 모양은 같음.
pub fn with_auto(p: &Value) -> Value {
    let mut q = p.clone();
    let names: Vec<(String, String)> = p["값"].as_array().cloned().unwrap_or_default().iter().map(|d| (s(&d["키"]), s(&d["이름"]))).collect();
    let mut defs = q["값"].as_array().cloned().unwrap_or_default();
    let mut used: Vec<String> = vec![];
    fn find_rep(n: &Value, out: &mut String) { for d in ["세로", "가로"] { for x in n[d].as_array().cloned().unwrap_or_default() { if out.is_empty() { if let Some(r) = x["반복"].as_str() { *out = r.to_string(); } } if let Some(sub) = x.get("틀") { find_rep(sub, out); } } } }
    fn walk(node: &mut Value, path: String, top: bool, names: &[(String, String)], defs: &mut Vec<Value>, used: &mut Vec<String>) {
        for dir in ["세로", "가로"] {
            let Some(items) = node[dir].as_array().cloned() else { continue };
            let n_items = items.len();
            let mut bars = 0;
            for (i, it) in items.iter().enumerate() {
                let here = format!("{}{}{}", path, if dir == "세로" { "s" } else { "g" }, i);
                if let Some(sub) = node[dir][i].get_mut("틀") { walk(sub, format!("{}.", here), false, names, defs, used); }
                if dir != "세로" || n_items < 2 { continue; }
                let Some(n) = it["크기"].as_f64().or_else(|| if it.get("크기").is_none() { Some(1.0) } else { None }) else { continue };
                if n <= 0.0 { continue; }
                let pt = &it["칸"];
                let k = s(&pt["k"]);
                let clean = |t: String| t.replace("{A}", "").replace("{nn}", "").replace("{n}", "").replace("{N}", "").trim().to_string();
                let name = match k.as_str() {
                    "bar" => { bars += 1; if i == 0 { "머리 띠".to_string() } else if i + 1 == n_items { "아래 띠".into() } else { let _ = bars; "가운데 띠".into() } }
                    "cap" => "설명 띠".into(),
                    "txt" | "acc" => { let l = clean(s(&pt["label"])); if l.is_empty() { "글".into() } else { l } }
                    "img" | "dwg" => { let l = clean(s(&pt["label"])); if l.is_empty() { "그림".into() } else { l } }
                    "num" | "kpi" | "tbl" => { let l = clean(s(&pt["label"])); if l.is_empty() { "표 · 수치".into() } else { l } }
                    "" if top && it.get("틀").is_some() => {
                        let mut rep = String::new();
                        find_rep(&it["틀"], &mut rep);
                        let nm = names.iter().find(|(k, _)| *k == rep).map(|(_, n)| n.trim_end_matches('수').trim().to_string()).unwrap_or_default();
                        if nm.is_empty() { continue } else { format!("{} 목록", nm) }
                    }
                    _ => continue,
                };
                let mut name = name;
                let mut j = 2;
                while used.contains(&name) { name = format!("{} {}", name.trim_end_matches(char::is_numeric).trim(), j); j += 1; }
                used.push(name.clone());
                let key = format!("자동:{}", here);
                let lo = ((n * 0.25) * 2.0).round().max(1.0) / 2.0;
                defs.push(json!({"키": key, "이름": format!("{} 높이", name), "종류": "비율", "기본": n, "최소": lo.min(n), "최대": (n * 4.0).max(lo + 1.0), "단위": "몫", "자동": true}));
                node[dir][i]["크기"] = json!(key);
            }
        }
    }
    if q["틀"].is_object() { walk(&mut q["틀"], String::new(), true, &names, &mut defs, &mut used); }
    q["값"] = Value::Array(defs);
    q
}

/// 프리셋으로 복합 칸 자료를 만듦 — old(같은 칸의 예전 자료)가 있으면 그림 · 글 · 이름을 옮김
/// v2.6.12: 값(그림 높이 · 개수 …)을 바꿔도 써 둔 글이 사라지지 않게
///   ① 같은 자리(id)는 그림 · 꾸밈과 함께, 글이 처음 글과 다르면(손봄 표시가 없어도) 글도 옮김
///   ② 틀과 다른 자리(Claude · 다른 판이 나눈 칸)에 있던 글 · 그림은 같은 종류의 빈자리에 차례로 옮김
///   ③ 그래도 들어갈 자리가 없으면 그 수를 「못옮김」에 적어 둠 (화면 · 명령이 알리고 지움)
pub fn make_dat(p0: &Value, given: &Value, old: Option<&Value>) -> Value {
    let pa = with_auto(p0);
    let p = &pa;
    let vals = clamp_vals(p, given);
    let mut parts = expand(p, &vals);
    let mut lost = 0;
    if let Some(old) = old {
        let olds = old["칸"].as_array().cloned().unwrap_or_default();
        let mut used = vec![false; olds.len()];
        let mut got = vec![false; parts.len()];
        fn carry(np: &mut Value, op: &Value, force: bool) {
            for f in ["src", "그림", "my"] { if !op[f].is_null() { np[f] = op[f].clone(); } }
            let mine = op["손봄"].as_bool().unwrap_or(false) || s(&op["text"]) != s(&np["text"]) || s(&op["label"]) != s(&np["label"]);
            if force || mine {
                np["text"] = op["text"].clone(); np["label"] = op["label"].clone();
                if mine { np["손봄"] = json!(true); }
            }
        }
        for (i, np) in parts.iter_mut().enumerate() {
            let id = s(&np["id"]);
            if let Some(j) = olds.iter().position(|o| s(&o["id"]) == id) { carry(np, &olds[j], false); used[j] = true; got[i] = true; }
        }
        // 예전 값으로 나눴을 때의 처음 글 — 이것과 같으면 써 둔 글이 아님
        let base = expand(p, &clamp_vals(p, &old["프리셋"]["값"]));
        let dflt = |o: &Value| base.iter().find(|b| s(&b["id"]) == s(&o["id"])).map(|b| s(&b["text"]) == s(&o["text"]) && s(&b["label"]) == s(&o["label"])).unwrap_or(false);
        let has = |o: &Value| !o["src"].is_null() || !o["그림"].is_null() || o["손봄"].as_bool().unwrap_or(false) || (!s(&o["text"]).trim().is_empty() && !dflt(o));
        for (j, op) in olds.iter().enumerate() {
            if used[j] || !has(op) { continue; }
            let k = s(&op["k"]);
            match (0..parts.len()).find(|&i| !got[i] && s(&parts[i]["k"]) == k) {
                Some(i) => { carry(&mut parts[i], op, true); got[i] = true; }
                None => { lost += 1; }
            }
        }
    }
    let mut d = json!({"종류": "복합", "간격": p["간격"].as_f64().unwrap_or(1.0),
        "프리셋": {"id": p["id"].clone(), "이름": p["이름"].clone(), "묶음": p["묶음"].clone(), "값": Value::Object(vals)},
        "칸": parts});
    if lost > 0 { d["못옮김"] = json!(lost); }
    d
}

/// 프리셋 파일 검사 — 고칠 점을 글로
pub fn check(p: &Value) -> Vec<String> {
    let mut e = vec![];
    let name = s(&p["이름"]);
    if s(&p["id"]).is_empty() { e.push("id가 없습니다".into()); }
    if name.is_empty() { e.push("이름이 없습니다".into()); }
    let kind = s(&p["종류"]);
    match kind.as_str() {
        "칸" => {
            if p["틀"].get("세로").is_none() && p["틀"].get("가로").is_none() { e.push(format!("{}: 틀에 「세로」나 「가로」가 없습니다", name)); }
            let keys: Vec<String> = p["값"].as_array().cloned().unwrap_or_default().iter().map(|d| s(&d["키"])).collect();
            let mut used = vec![];
            fn walk(n: &Value, used: &mut Vec<String>, e: &mut Vec<String>) {
                for dir in ["세로", "가로"] {
                    for it in n[dir].as_array().cloned().unwrap_or_default() {
                        for f in ["크기", "반복", "있으면"] { if let Some(t) = it[f].as_str() { let t = t.trim_start_matches('!'); if t.parse::<f64>().is_err() { used.push(t.into()); } } }
                        if let Some(sp) = it.get("사이") { walk(&json!({"가로": [sp]}), used, e); }
                        if let Some(sub) = it.get("틀") { walk(sub, used, e); }
                        if let Some(pt) = it.get("칸") {
                            let k = s(&pt["k"]);
                            if !KINDS.contains(&k.as_str()) { e.push(format!("모르는 부분 종류 「{}」", k)); }
                            for key in STYLE_KEYS { if let Some(t) = pt[key].as_str() { if let Some(v) = t.strip_prefix('@') { used.push(v.into()); } } }
                        }
                    }
                }
            }
            walk(&p["틀"], &mut used, &mut e);
            for u in used { if !keys.contains(&u) { e.push(format!("{}: 값 「{}」이 「값」 목록에 없습니다", name, u)); } }
            let n = expand(p, &defaults(p)).len();
            if n == 0 { e.push(format!("{}: 기본값으로 펼친 칸이 0개입니다", name)); }
        }
        "머리" => {
            let nh = p["줄수"].as_i64().unwrap_or(2);
            if !(1..=2).contains(&nh) { e.push(format!("{}: 머리 줄수는 1 또는 2", name)); }
            let parts = p["부분"].as_array().cloned().unwrap_or_default();
            if parts.is_empty() { e.push(format!("{}: 「부분」이 없습니다", name)); }
            for (i, pt) in parts.iter().enumerate() {
                let w = s(&pt["무엇"]);
                if !HEAD_WHAT.contains(&w.as_str()) { e.push(format!("{}: {}번째 부분 「무엇」은 {} 가운데 하나", name, i + 1, HEAD_WHAT.join(" · "))); }
                let g: Vec<i64> = pt["자리"].as_array().map(|a| a.iter().filter_map(|v| v.as_i64()).collect()).unwrap_or_default();
                if g.len() != 4 || g[0] < 0 || g[1] < 1 || g[0] + g[1] > 12 || g[2] < 0 || g[3] < 1 || g[2] + g[3] > nh { e.push(format!("{}: {}번째 부분 자리 [열,열수,줄,줄수]가 12열 × {}줄 밖", name, i + 1, nh)); }
            }
        }
        "칸묶음" | "쪽" => {
            if p["슬롯"].as_array().map(|a| a.is_empty()).unwrap_or(true) { e.push(format!("{}: 슬롯이 없습니다", name)); }
        }
        _ => e.push(format!("{}: 종류는 칸 · 칸묶음 · 쪽 · 머리 중 하나여야 합니다 (지금 「{}」)", name, kind)),
    }
    if let Some(sz) = p["크기"].as_array() {
        let ok = sz.len() == 2 && sz.iter().all(|v| v.as_i64().map(|x| (1..=12).contains(&x)).unwrap_or(false));
        if !ok { e.push(format!("{}: 크기는 [가로 칸 수, 세로 칸 수] 1~12", name)); }
    } else if kind == "칸" { e.push(format!("{}: 크기가 없습니다", name)); }
    e
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn part_img_fit_modes() {
        // 칸 안 100×50mm, 그림 2:1 → 가로 · 세로 모두 꼭 맞음
        let b = part_img_box("좌우", 1.0, 100.0, 50.0, 50.0, 0.0, 100.0); // 정사각 그림을 너비에 맞춤 → 높이 2배, 위에 붙임
        assert!((b[2] - 1.0).abs() < 1e-9 && (b[3] - 2.0).abs() < 1e-9 && b[1].abs() < 1e-9);
        let b = part_img_box("좌우", 1.0, 100.0, 50.0, 50.0, 100.0, 100.0); // 아래로 붙임 → 위 -1
        assert!((b[1] + 1.0).abs() < 1e-9);
        let b = part_img_box("상하", 4.0, 100.0, 50.0, 0.0, 50.0, 100.0); // 4:1 그림을 높이에 맞춤 → 너비 2배, 왼쪽 붙임
        assert!((b[3] - 1.0).abs() < 1e-9 && (b[2] - 2.0).abs() < 1e-9 && b[0].abs() < 1e-9);
        let b = part_img_box("채움", 1.0, 100.0, 50.0, 50.0, 50.0, 60.0); // 채움은 100% 아래로 안 줄임
        assert!((b[2] - 1.0).abs() < 1e-9);
        let b = part_img_box("직접", 1.0, 100.0, 50.0, 50.0, 50.0, 50.0); // 직접은 줄일 수 있음
        assert!((b[2] - 0.5).abs() < 1e-9);
        assert!(part_val("fit", &json!("좌우")).is_ok() && part_val("fit", &json!("옆")).is_err());
        assert!(part_val("zm", &json!(500)).is_err() && part_val("px", &json!(30)).is_ok());
    }
    #[test]
    fn tracks_keep_fixed_rows() {
        // 위 띠 0.1 · 그림 0.6 · 아래 글 0.3, 높이 100mm → 위 5mm 고정 · 아래 20mm 고정 · 그림 채움
        let mut d = json!({"칸": [{"k":"bar","x":0,"y":0,"w":1,"h":0.1},{"k":"img","x":0,"y":0.1,"w":1,"h":0.6},{"k":"txt","x":0,"y":0.7,"w":1,"h":0.3}]});
        d["줄"] = json!([{"방식":"mm","값":5},{"방식":"채움","값":0},{"방식":"mm","값":20}]);
        let r = resolve_parts(&d, 50.0, 100.0);
        assert!((r[0][3] - 0.05).abs() < 1e-6 && (r[2][3] - 0.2).abs() < 1e-6 && (r[1][3] - 0.75).abs() < 1e-6);
        // 칸이 200mm로 커지면 고정 줄은 그대로, 그림만 커짐
        let r2 = resolve_parts(&d, 50.0, 200.0);
        assert!((r2[0][3] * 200.0 - 5.0).abs() < 1e-6 && (r2[2][3] * 200.0 - 20.0).abs() < 1e-6);
        // 띠 수가 다르면 거절
        assert!(track_check(&d, 'y', &json!([{"방식":"mm","값":5}])).is_err());
        // 값이 없으면 그대로
        d.as_object_mut().unwrap().remove("줄");
        assert!((resolve_parts(&d, 50.0, 100.0)[1][3] - 0.6).abs() < 1e-9);
    }
    fn cmp() -> Value {
        json!({"id": "t", "이름": "3열 비교", "종류": "칸", "크기": [6, 4],
          "값": [{"키": "열", "종류": "수", "기본": 3, "최소": 2, "최대": 5}, {"키": "머리", "종류": "비율", "기본": 20},
                 {"키": "색", "종류": "색", "기본": "#333"}, {"키": "아래", "종류": "켬", "기본": false}],
          "틀": {"세로": [
            {"크기": "머리", "틀": {"가로": [{"반복": "열", "사이": {"크기": 0.2, "칸": {"k": "arr"}}, "칸": {"k": "bar", "text": "STEP {n}", "bg": "@색"}}]}},
            {"크기": 80, "틀": {"가로": [{"반복": "열", "칸": {"k": "img", "label": "그림 {A}"}}]}},
            {"크기": 10, "있으면": "아래", "칸": {"k": "cap"}}]}})
    }
    #[test]
    fn expand_counts() {
        let p = cmp();
        let ps = expand(&p, &defaults(&p));
        assert_eq!(ps.len(), 3 + 2 + 3);
        assert_eq!(ps[0]["text"], "STEP 1");
        assert_eq!(ps[0]["st"]["bg"], "#333");
        let d = make_dat(&p, &json!({"열": 9, "아래": true}), None);
        assert_eq!(d["프리셋"]["값"]["열"], 5);
        assert_eq!(d["칸"].as_array().unwrap().len(), 5 + 4 + 5 + 1);
        assert!(check(&p).is_empty(), "{:?}", check(&p));
    }
    #[test]
    fn keeps_content() {
        let p = cmp();
        let mut d = make_dat(&p, &json!({}), None);
        let j = d["칸"].as_array().unwrap().iter().position(|x| x["k"] == "img").unwrap();
        d["칸"][j]["src"] = json!("a.jpg");
        let d2 = make_dat(&p, &json!({"열": 4}), Some(&d));
        assert!(d2["칸"].as_array().unwrap().iter().any(|x| x["src"] == "a.jpg"));
    }
    #[test]
    fn parts_settings() {
        let p = cmp();
        let mut d = make_dat(&p, &json!({}), None);
        let n = d["칸"].as_array().unwrap().len();
        let all = part_targets(&d, &Value::Null).unwrap();
        assert_eq!(all.len(), n);
        let imgs = part_targets(&d, &json!("그림")).unwrap();
        assert!(!imgs.is_empty());
        assert!(part_set(&mut d, &imgs, &json!({"va": "옆"})).is_err());
        part_set(&mut d, &imgs, &json!({"이름": false, "va": "아래"})).unwrap();
        let j = part_put_image(&mut d, None, "pic1").unwrap();
        assert_eq!(d["칸"][j]["src"], "pic1");
        // 값을 바꿔 다시 나눠도 같은 자리면 설정 · 그림 남음
        let d2 = make_dat(&p, &json!({}), Some(&d));
        assert_eq!(d2["칸"][imgs[0]]["my"]["va"], "아래");
        assert_eq!(d2["칸"][j]["src"], "pic1");
        part_set(&mut d, &imgs, &json!({"va": null, "이름": null})).unwrap();
        assert!(d["칸"][imgs[0]].get("my").is_none());
    }
    #[test]
    fn keeps_text_without_flag() {
        // 2026-12-20 작가님: 현황 그림 높이를 바꾸자 글이 다 사라짐 — Claude가 넣은 글(손봄 표시 없음)
        let p = cmp();
        let mut d = make_dat(&p, &json!({}), None);
        let j = d["칸"].as_array().unwrap().iter().position(|x| x["k"] == "bar").unwrap();
        d["칸"][j]["text"] = json!("내가 쓴 글");
        let d2 = make_dat(&p, &json!({"열": 4}), Some(&d));
        assert!(d2["칸"].as_array().unwrap().iter().any(|x| x["text"] == "내가 쓴 글" && x["손봄"] == true));
        assert!(d2.get("못옮김").is_none());
    }
    #[test]
    fn moves_foreign_parts() {
        // 틀과 다른 자리(id)로 나뉜 칸의 글도 같은 종류 빈자리로 옮김
        let p = cmp();
        let mut d = make_dat(&p, &json!({}), None);
        for (n, x) in d["칸"].as_array_mut().unwrap().iter_mut().enumerate() { x["id"] = json!(format!("p{}", n)); if x["k"] == "bar" { x["text"] = json!(format!("글{}", n)); } }
        let ntxt = d["칸"].as_array().unwrap().iter().filter(|x| x["k"] == "bar").count();
        let d2 = make_dat(&p, &json!({}), Some(&d));
        let kept = d2["칸"].as_array().unwrap().iter().filter(|x| s(&x["text"]).starts_with("글")).count();
        assert_eq!(kept + d2["못옮김"].as_i64().unwrap_or(0) as usize, ntxt);
        assert!(kept > 0);
    }
    #[test]
    fn defaults_not_counted_lost() {
        let p = cmp();
        let d = make_dat(&p, &json!({}), None);
        let d2 = make_dat(&p, &json!({"열": 1}), Some(&d));
        assert!(d2.get("못옮김").is_none());
    }
    #[test]
    fn auto_band_heights() {
        let p = cmp();
        let a = with_auto(&p);
        let keys: Vec<String> = a["값"].as_array().unwrap().iter().filter(|d| d["자동"] == true).map(|d| s(&d["이름"])).collect();
        assert!(keys.iter().any(|k| k.contains("설명 띠 높이")), "{:?}", keys);
        let d1 = make_dat(&p, &json!({"아래": true}), None);
        let cap1 = d1["칸"].as_array().unwrap().iter().find(|x| x["k"] == "cap").unwrap()["h"].as_f64().unwrap();
        let key = a["값"].as_array().unwrap().iter().find(|d| s(&d["이름"]).contains("설명 띠")).map(|d| s(&d["키"])).unwrap();
        let d2 = make_dat(&p, &json!({"아래": true, key.clone(): 30}), Some(&d1));
        let cap2 = d2["칸"].as_array().unwrap().iter().find(|x| x["k"] == "cap").unwrap()["h"].as_f64().unwrap();
        assert!(cap2 > cap1 * 2.0, "{} {}", cap1, cap2);
        assert!(d2.get("못옮김").is_none());
    }
}
