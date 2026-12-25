//! 색 프리셋 (v2.6.13) — 통합정보.색프리셋
//!
//! 모양: `{"목록": [{"이름", "색": [10 × "#RRGGBB"], "역할": [10 × "주조"|"보조"|"강조"|"글자"|"바탕"], "제한": 0..10, "기준": "글"}],
//!         "묶음": {"<쪽 묶음 열쇠>": 프리셋 번호(0부터)}}`
//! 칸에는 색 값 대신 「몇 번 색」을 `"$1"` … `"$10"` 으로 적는다 (작가 결정 12-20: 프리셋을 바꾸면 같은 번호의 색을 받음).
//! `#RRGGBB` 로 적힌 색은 「직접 지정」 — 프리셋을 바꿔도 그대로.
//! 화면은 쪽마다 `--c1 … --c10` 을 깔고 `$n` 을 `var(--cn)` 으로 그린다.
use serde_json::{json, Map, Value};

pub const N: usize = 10;
/// 새 문서의 첫 프리셋 (주조 3 · 보조 3 · 강조 2 · 글자 2 — 작가 말씀 12-20)
pub const DEF: [&str; N] = ["#2E6E79", "#6E9BA3", "#DCE9EB", "#B08A5B", "#D9C3A5", "#F4ECE4", "#C23B33", "#C98A12", "#1B272B", "#5F6B70"];
pub const ROLES: [&str; N] = ["주조", "주조", "주조", "보조", "보조", "보조", "강조", "강조", "글자", "글자"];
pub const ROLE_NAMES: [&str; 5] = ["주조", "보조", "강조", "글자", "바탕"];

/// 꾸밈 안 색 열쇠 (sty · 칸 스타일 · 조각 st · 셀 꾸밈)
pub const STY_COLOR_KEYS: [&str; 6] = ["bg", "fg", "bc", "mkc", "lfc", "bd"];

/// "$3" → Some(3)
pub fn slot(s: &str) -> Option<usize> {
    let r = s.strip_prefix('$')?;
    let n: usize = r.parse().ok()?;
    if (1..=N).contains(&n) { Some(n) } else { None }
}
pub fn is_hex(s: &str) -> bool { s.starts_with('#') && (s.len() == 4 || s.len() == 7 || s.len() == 9) && s[1..].chars().all(|c| c.is_ascii_hexdigit()) }
/// 색 글 → CSS 값 ("$3" → var(--c3), 나머지는 그대로)
pub fn css(s: &str) -> String { match slot(s) { Some(n) => format!("var(--c{})", n), None => s.to_string() } }
/// 그릴 수 있는 색인가 (#hex 또는 $n)
pub fn ok(s: &str) -> bool { is_hex(s) || slot(s).is_some() }

pub fn fresh(name: &str) -> Value {
    json!({"이름": name, "색": DEF.to_vec(), "역할": ROLES.to_vec(), "제한": 0, "기준": ""})
}
/// 통합정보에서 프리셋 목록 (없으면 빈 목록)
pub fn list(info: &Value) -> Vec<Value> { info["색프리셋"]["목록"].as_array().cloned().unwrap_or_default() }
/// 쪽 묶음이 쓰는 프리셋 번호 (0부터, 없으면 0)
pub fn idx_of(info: &Value, bundle: &str) -> usize {
    let n = list(info).len().max(1);
    (info["색프리셋"]["묶음"][bundle].as_u64().unwrap_or(0) as usize).min(n - 1)
}
/// 프리셋 하나의 열 색 (모자라면 기본으로 채움)
pub fn colors(p: &Value) -> Vec<String> {
    (0..N).map(|i| p["색"][i].as_str().filter(|c| is_hex(c)).unwrap_or(DEF[i]).to_string()).collect()
}
pub fn roles(p: &Value) -> Vec<String> {
    (0..N).map(|i| p["역할"][i].as_str().filter(|r| ROLE_NAMES.contains(r)).unwrap_or(ROLES[i]).to_string()).collect()
}
/// 쓸 수 있는 색 수 (제한이 있으면 그 수, 없으면 10)
pub fn usable(p: &Value) -> usize { match p["제한"].as_u64() { Some(n) if n > 0 => (n as usize).min(N), _ => N } }
/// 묶음 · 색 글 → 실제 #hex
pub fn hex(info: &Value, bundle: &str, s: &str) -> String {
    match slot(s) {
        Some(n) => { let l = list(info); let p = l.get(idx_of(info, bundle)).cloned().unwrap_or_else(|| fresh("프리셋 1")); colors(&p)[n - 1].clone() }
        None => s.to_string(),
    }
}

fn rgb(c: &str) -> Option<(f64, f64, f64)> {
    if !is_hex(c) { return None; }
    let h = &c[1..];
    let h: String = if h.len() == 3 { h.chars().flat_map(|x| [x, x]).collect() } else { h[..6].to_string() };
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|v| v as f64);
    Some((p(0)?, p(2)?, p(4)?))
}
/// 두 색의 거리 (사람 눈에 가깝게 무게를 둔 RGB 거리)
pub fn dist(a: &str, b: &str) -> f64 {
    match (rgb(a), rgb(b)) {
        (Some((r1, g1, b1)), Some((r2, g2, b2))) => { let rm = (r1 + r2) / 2.0; ((2.0 + rm / 256.0) * (r1 - r2).powi(2) + 4.0 * (g1 - g2).powi(2) + (2.0 + (255.0 - rm) / 256.0) * (b1 - b2).powi(2)).sqrt() }
        _ => f64::MAX,
    }
}
/// 열 색 가운데 가장 가까운 번호 (1부터, 쓸 수 있는 수 안에서)
pub fn nearest(cols: &[String], c: &str, usable: usize) -> usize {
    (0..usable.min(cols.len())).min_by(|&i, &j| dist(&cols[i], c).partial_cmp(&dist(&cols[j], c)).unwrap()).map(|i| i + 1).unwrap_or(1)
}
fn norm(c: &str) -> String { let c = c.trim().to_uppercase(); if c.len() == 4 { let h: String = c[1..].chars().flat_map(|x| [x, x]).collect(); format!("#{}", h) } else { c[..7.min(c.len())].to_string() } }
/// 종이색은 프리셋으로 옮기지 않음 (흰 바탕이 프리셋 색 하나를 차지하지 않게)
fn paper(c: &str) -> bool { matches!(norm(c).as_str(), "#FFFFFF") }

/// 꾸밈 하나 안의 색 자리들을 돌며 f 를 부름 (sty · 칸 스타일 · 조각 st · 셀 꾸밈 모양)
fn walk_sty(st: &mut Value, f: &mut dyn FnMut(&mut Value)) {
    let Some(o) = st.as_object_mut() else { return };
    for k in STY_COLOR_KEYS { if let Some(v) = o.get_mut(k) { f(v); } }
    if let Some(s) = o.get_mut("sub").and_then(|v| v.as_object_mut()) { for k in ["색", "글색"] { if let Some(v) = s.get_mut(k) { f(v); } } }
}
/// 자료 하나 안의 색 자리 (줄색 · 셀꾸밈 · 복합 칸 프리셋 값 · 조각 꾸밈)
fn walk_dat(d: &mut Value, f: &mut dyn FnMut(&mut Value)) {
    if let Some(a) = d.get_mut("줄색").and_then(|v| v.as_array_mut()) { for v in a { f(v); } }
    if let Some(o) = d.get_mut("셀꾸밈").and_then(|v| v.as_object_mut()) { for (_, c) in o.iter_mut() { walk_sty(c, f); } }
    if let Some(o) = d.get_mut("프리셋").and_then(|p| p.get_mut("값")).and_then(|v| v.as_object_mut()) { for (_, v) in o.iter_mut() { f(v); } }
    if let Some(a) = d.get_mut("칸").and_then(|v| v.as_array_mut()) { for p in a { if let Some(st) = p.get_mut("st") { walk_sty(st, f); } } }
}
/// 문서 전체의 색 자리 (편집.sty · 편집.dat · 통합정보.칸스타일)
pub fn walk(sty: &mut Map<String, Value>, dat: &mut Map<String, Value>, styles: &mut Value, f: &mut dyn FnMut(&mut Value)) {
    for (_, s) in sty.iter_mut() { walk_sty(s, f); }
    for (_, d) in dat.iter_mut() { walk_dat(d, f); }
    if let Some(o) = styles.as_object_mut() { for (_, s) in o.iter_mut() { walk_sty(s, f); } }
}

/// 처음 여는 문서: 쓰인 색으로 첫 프리셋을 채우고 칸 색을 「몇 번 색」으로 바꿈 (작가 승인 12-20).
/// 돌려줌: (첫 프리셋, 바꾼 자리 수, 가까운 색으로 합친 색 수)
pub fn migrate(sty: &mut Map<String, Value>, dat: &mut Map<String, Value>, styles: &mut Value) -> (Value, usize, usize) {
    // 1) 쓰인 색 세기
    let mut cnt: Vec<(String, usize)> = Vec::new();
    walk(sty, dat, styles, &mut |v| {
        if let Some(c) = v.as_str().filter(|c| is_hex(c) && !paper(c)) {
            let c = norm(c);
            match cnt.iter_mut().find(|x| x.0 == c) { Some(x) => x.1 += 1, None => cnt.push((c, 1)) }
        }
    });
    cnt.sort_by(|a, b| b.1.cmp(&a.1));
    // 2) 아주 가까운 색은 하나로 (많이 쓴 쪽으로)
    let mut picks: Vec<String> = Vec::new();
    let mut merged = 0;
    for (c, _) in &cnt {
        if picks.iter().any(|p| dist(p, c) < 30.0) { merged += 1; continue; }
        if picks.len() < N { picks.push(c.clone()); } else { merged += 1; }
    }
    // 3) 모자라면 기본 색 가운데 이미 고른 색과 먼 것으로 채움
    for d in DEF { if picks.len() >= N { break; } if !picks.iter().any(|p| dist(p, d) < 30.0) { picks.push(d.to_string()); } }
    for d in DEF { if picks.len() >= N { break; } picks.push(d.to_string()); }
    // 4) 역할과 자리: 가장 어두운 둘은 글자(9 · 10번), 나머지는 많이 쓴 차례대로 주조 3 · 보조 3 · 강조 2
    let lum = |c: &str| rgb(c).map(|(r, g, b)| 0.299 * r + 0.587 * g + 0.114 * b).unwrap_or(128.0);
    let mut idx: Vec<usize> = (0..N).collect();
    idx.sort_by(|&a, &b| lum(&picks[a]).partial_cmp(&lum(&picks[b])).unwrap());
    let dark: Vec<usize> = idx[..2].to_vec();
    let mut ord: Vec<String> = (0..N).filter(|i| !dark.contains(i)).map(|i| picks[i].clone()).collect();
    ord.extend(dark.iter().map(|&i| picks[i].clone()));
    let picks = ord;
    // 5) 칸 색을 가장 가까운 번호로
    let mut changed = 0;
    walk(sty, dat, styles, &mut |v| {
        if let Some(c) = v.as_str().filter(|c| is_hex(c) && !paper(c)) { *v = json!(format!("${}", nearest(&picks, c, N))); changed += 1; }
    });
    (json!({"이름": "프리셋 1", "색": picks, "역할": ROLES.to_vec(), "제한": 0, "기준": ""}), changed, merged)
}

/// 쓸 수 있는 수 밖의 색을 쓴 자리 (검사용) — 「$n」 중 n > 제한
pub fn outside(p: &Value, s: &str) -> bool { slot(s).map(|n| n > usable(p)).unwrap_or(false) }

/// AI 다듬기: 직접 적힌 #hex 를 프리셋의 가장 가까운 번호로 (셀꾸밈 · 줄색). 돌려줌: 바꾼 수
pub fn snap_dat(d: &mut Value, p: &Value) -> usize {
    let cols = colors(p);
    let u = usable(p);
    let mut n = 0;
    walk_dat(d, &mut |v| { if let Some(c) = v.as_str().filter(|c| is_hex(c) && !paper(c)) { *v = json!(format!("${}", nearest(&cols, c, u))); n += 1; } });
    n
}

/// 쪽 → 묶음 이름 (화면 bundle.rs 와 같은 규칙: 프로젝트 구역 P01… · 그 밖은 묶음 이름 앞부분 · 마무리 · 공통)
pub fn page_bundle(plan: &Value, p: usize) -> String {
    let pg = &plan["쪽"][p];
    let sec = pg["구역"].as_str().unwrap_or("");
    let mb = pg["묶음"].as_str().unwrap_or("");
    if sec.starts_with('P') { sec.to_string() } else if !mb.is_empty() { mb.split(" · ").next().unwrap_or(mb).to_string() } else if sec == "E" { "마무리".into() } else { "공통".into() }
}
/// 꾸밈 · 자료에 쓰인 번호 색 모으기
pub fn used_slots(sty: &Value, dat: &Value, acc: &mut std::collections::BTreeSet<usize>) {
    let mut f = |v: &mut Value| { if let Some(n) = v.as_str().and_then(slot) { acc.insert(n); } };
    let (mut a, mut b) = (sty.clone(), dat.clone());
    walk_sty(&mut a, &mut f);
    walk_dat(&mut b, &mut f);
}
fn chroma(c: &str) -> f64 { rgb(c).map(|(r, g, b)| r.max(g).max(b) - r.min(g).min(b)).unwrap_or(0.0) }
/// AI 다듬기 — 작가 결정(12-20): 붙여 넣은 엑셀 색(#hex)을 프리셋 안으로.
/// 먼저 가까운 색이면 그 번호로. 강조 계열(채도 높고 프리셋에 가까운 색이 없음)이면 이 묶음에서 아직 안 쓴 번호를 차례대로
/// 그 색으로 바꿔(변형) 씀 — fill_rest=false 면 늘 가까운 번호로만. 돌려줌: (바꾼 자리 수, 새로 채운 번호들)
pub fn snap_rule(d: &mut Value, p: &mut Value, used: &std::collections::BTreeSet<usize>, fill_rest: bool) -> (usize, Vec<usize>) {
    let mut cols = colors(p);
    let u = usable(p);
    // 남은 번호: 강조 역할 자리부터 (주조 · 글자 색은 될 수 있으면 지킴), 같은 역할 안에서는 번호 차례
    let rl = roles(p);
    let rank = |n: &usize| match rl.get(n - 1).map(|s| s.as_str()) { Some("강조") => 0, Some("보조") => 1, Some("바탕") => 2, Some("주조") => 3, _ => 4 };
    let mut free: Vec<usize> = (1..=u).filter(|n| !used.contains(n)).collect();
    free.sort_by_key(|n| (rank(n), *n));
    let mut map: Vec<(String, usize)> = vec![];
    let mut filled = vec![];
    // 많이 나온 색부터
    let mut seen: Vec<(String, usize)> = vec![];
    walk_dat(d, &mut |v| { if let Some(c) = v.as_str().filter(|c| is_hex(c) && !paper(c)) { let c = norm(c); match seen.iter_mut().find(|x| x.0 == c) { Some(x) => x.1 += 1, None => seen.push((c, 1)) } } });
    seen.sort_by(|a, b| b.1.cmp(&a.1));
    for (c, _) in &seen {
        let n = nearest(&cols, c, u);
        let far = dist(&cols[n - 1], c) > 45.0;
        if fill_rest && far && chroma(c) > 50.0 && !free.is_empty() {
            let slot_n = free.remove(0);
            cols[slot_n - 1] = c.clone();
            filled.push(slot_n);
            map.push((c.clone(), slot_n));
        } else { map.push((c.clone(), n)); }
    }
    let mut changed = 0;
    walk_dat(d, &mut |v| { if let Some(c) = v.as_str().filter(|c| is_hex(c) && !paper(c)) { let c = norm(c); if let Some((_, n)) = map.iter().find(|x| x.0 == c) { *v = json!(format!("${}", n)); changed += 1; } } });
    if !filled.is_empty() { p["색"] = json!(cols); }
    (changed, filled)
}

// ───────── 셀 꾸밈 (v2.6.13) — 자료.셀꾸밈["줄,열"] = {bg, fg, b, al} ─────────
pub const CELL_KEYS: [&str; 4] = ["bg", "fg", "b", "al"];
pub fn cell_key(r: usize, c: usize) -> String { format!("{},{}", r, c) }
fn parse_key(k: &str) -> Option<(usize, usize)> { let (a, b) = k.split_once(',')?; Some((a.trim().parse().ok()?, b.trim().parse().ok()?)) }
/// 셀 하나의 모양 → style 글
pub fn cell_css(d: &Value, r: usize, c: usize) -> String {
    let o = &d["셀꾸밈"][cell_key(r, c)];
    if !o.is_object() { return String::new(); }
    let mut s = String::new();
    if let Some(v) = o["bg"].as_str().filter(|v| ok(v)) { s += &format!("background:{};", css(v)); }
    if let Some(v) = o["fg"].as_str().filter(|v| ok(v)) { s += &format!("color:{};", css(v)); }
    if let Some(b) = o["b"].as_bool() { s += if b { "font-weight:700;" } else { "font-weight:400;" }; }
    if let Some(a) = o["al"].as_str() { s += match a { "가운데" => "text-align:center;", "오른쪽" => "text-align:right;", "왼쪽" => "text-align:left;", _ => "" }; }
    // v2.6.14: pt 글자 크기 · w 굵기 · lh 줄 간격(%) · ls 자간(%) · pd [위,오른,아래,왼] mm · nw 한 줄 · va 세로 · bt/bb/bl/br 선 "굵기 #색"
    if let Some(v) = o["pt"].as_f64() { s += &format!("font-size:{}pt;", v.clamp(2.0, 120.0)); }
    if let Some(v) = o["w"].as_f64() { s += &format!("font-weight:{};", v.clamp(100.0, 900.0)); }
    if let Some(v) = o["lh"].as_f64() { s += &format!("line-height:{:.3};", (v / 100.0).clamp(0.5, 4.0)); }
    if let Some(v) = o["ls"].as_f64() { s += &format!("letter-spacing:{:.3}em;", v / 100.0); }
    if let Some(a) = o["pd"].as_array().filter(|a| a.len() == 4) { s += &format!("padding:{};", a.iter().map(|x| format!("{:.3}mm", x.as_f64().unwrap_or(0.0).max(0.0))).collect::<Vec<_>>().join(" ")); }
    if o["nw"].as_bool() == Some(true) { s += "white-space:nowrap;"; }
    if let Some(a) = o["va"].as_str() { s += match a { "가운데" => "vertical-align:middle;", "아래" => "vertical-align:bottom;", "위" => "vertical-align:top;", _ => "" }; }
    for (k, p) in [("bt", "border-top"), ("bb", "border-bottom"), ("bl", "border-left"), ("br", "border-right")] {
        if let Some(l) = o[k].as_str() { let mut it = l.split_whitespace(); let w: f64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0.0); let c = it.next().filter(|c| ok(c)).unwrap_or("#1B272B"); s += &if w <= 0.0 { format!("{}:none;", p) } else { format!("{}:{:.2}mm solid {};", p, w.min(5.0), css(c)) }; }
    }
    s
}
/// 셀 꾸밈 값 검사
pub fn check_cell(v: &Value) -> Result<(), String> {
    let o = v.as_object().ok_or("셀 꾸밈은 {bg, fg, b, al} 묶음")?;
    for (k, x) in o {
        if x.is_null() { continue; }
        match k.as_str() {
            "bg" | "fg" => if !x.as_str().map(ok).unwrap_or(false) { return Err(format!("셀 {}는 #RRGGBB 또는 $1~$10", k)); },
            "b" => if !x.is_boolean() { return Err("셀 b(굵게)는 true|false".into()); },
            "al" => if !matches!(x.as_str(), Some("왼쪽" | "가운데" | "오른쪽")) { return Err("셀 al(정렬)은 왼쪽|가운데|오른쪽".into()); },
            _ => return Err(format!("셀 꾸밈에 모르는 값 「{}」 (bg · fg · b · al)", k)),
        }
    }
    Ok(())
}
/// 셀 몇 개에 꾸밈 값 하나를 넣거나(null = 지움) — 빈 묶음은 치움
pub fn set_cells(d: &mut Value, cells: &[(usize, usize)], key: &str, v: &Value) {
    if !d["셀꾸밈"].is_object() { d["셀꾸밈"] = json!({}); }
    let m = d["셀꾸밈"].as_object_mut().unwrap();
    for (r, c) in cells {
        let ck = cell_key(*r, *c);
        if key == "*" { m.shift_remove(&ck); continue; }
        let e = m.entry(ck.clone()).or_insert(json!({}));
        if !e.is_object() { *e = json!({}); }
        if v.is_null() { e.as_object_mut().unwrap().shift_remove(key); } else { e[key] = v.clone(); }
        if e.as_object().map(|o| o.is_empty()).unwrap_or(false) { m.shift_remove(&ck); }
    }
    if m.is_empty() { d.as_object_mut().unwrap().shift_remove("셀꾸밈"); }
}
/// 줄(row=true) · 열을 at 자리에 넣거나(+1) 뺄(-1) 때 셀 꾸밈 자리를 함께 옮김
pub fn shift_cells(d: &mut Value, row: bool, at: usize, delta: i32) {
    crate::xl::shift_merges(d, row, at, delta);
    shift_shape(d, row, at, delta);
    let Some(m) = d.get("셀꾸밈").and_then(|v| v.as_object()).cloned() else { return };
    let mut out = Map::new();
    for (k, v) in m {
        let Some((r, c)) = parse_key(&k) else { continue };
        let x = if row { r } else { c };
        let nx = if delta < 0 { if x == at { continue } else if x > at { x - 1 } else { x } } else if x >= at { x + 1 } else { x };
        out.insert(if row { cell_key(nx, c) } else { cell_key(r, nx) }, v);
    }
    if out.is_empty() { d.as_object_mut().map(|o| o.shift_remove("셀꾸밈")); } else { d["셀꾸밈"] = Value::Object(out); }
    if delta > 0 { copy_near(d, row, at); }
}

fn sizes(d: &Value, key: &str) -> Vec<f64> { d["표꼴"][key].as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect()).unwrap_or_default() }
/// 전체 크기를 total(mm)에 맞춰 비율대로 · 소수 셋째 자리
fn keep_total(v: &mut [f64], total: f64) {
    let sum: f64 = v.iter().sum();
    if sum > 0.0 && total > 0.0 { for x in v.iter_mut() { *x = (*x * total / sum * 1000.0).round() / 1000.0; } }
}
/// v2.6.20 너비 · 높이를 정한 표(표꼴)에서 줄 · 열을 넣고 빼면 그 목록도 함께 — 표 전체 크기는 그대로
/// (줄을 뺄 때만 그만큼 낮아짐). 새 줄 · 열은 옆 것의 크기와 꾸밈(글 서식 조각은 빼고)을 이어받음
fn shift_shape(d: &mut Value, row: bool, at: usize, delta: i32) {
    if !d["표꼴"].is_object() { return; }
    let key = if row { "줄" } else { "열" };
    let mut v = sizes(d, key);
    if v.is_empty() { return; }
    let total: f64 = v.iter().sum();
    if delta > 0 {
        if at > v.len() { return; }
        let near = at.saturating_sub(1).min(v.len() - 1);
        if row { let h = v[near]; v.insert(at, h); keep_total(&mut v, total); }
        else { let w = (v[near] / 2.0 * 1000.0).round() / 1000.0; v[near] = w; v.insert(at, w); }
    } else {
        if at >= v.len() || v.len() == 1 { return; }
        v.remove(at);
        if !row { keep_total(&mut v, total); }
    }
    d["표꼴"][key] = json!(v);
}
/// shift_cells로 자리를 옮긴 뒤 부름: 새 줄 · 열의 꾸밈을 옆에서 가져옴 (표꼴 표만)
fn copy_near(d: &mut Value, row: bool, at: usize) {
    if !d["표꼴"].is_object() { return; }
    let from = if at == 0 { 1 } else { at - 1 };
    let Some(m) = d.get("셀꾸밈").and_then(|v| v.as_object()).cloned() else { return };
    let mut out = m.clone();
    for (k, v) in &m {
        let Some((r, c)) = parse_key(k) else { continue };
        if (if row { r } else { c }) != from { continue; }
        let mut v = v.clone();
        if let Some(o) = v.as_object_mut() { o.shift_remove("rt"); }
        out.insert(if row { cell_key(at, c) } else { cell_key(r, at) }, v);
    }
    d["셀꾸밈"] = Value::Object(out);
}
/// 표를 통째로 새로 붙일 때: 정해 둔 너비 · 높이(표꼴)를 이어받음 — 줄 · 열 수가 달라도 전체 크기는 그대로
pub fn keep_shape(d: &mut Value, old: Value, rows: usize, cols: usize) {
    if !old.is_object() { return; }
    d["표꼴"] = old;
    for (key, n) in [("열", cols), ("줄", rows)] {
        let mut v = sizes(d, key);
        if v.is_empty() || v.len() <= n || n == 0 { continue; }
        let total: f64 = v.iter().sum();
        v.truncate(n);
        keep_total(&mut v, total);
        d["표꼴"][key] = json!(v);
    }
    grow_shape(d, rows, cols);
}
/// 붙여넣기로 줄 · 열이 늘어난 표: 모자란 너비 · 높이를 평균 값으로 채우고 전체 크기는 그대로
pub fn grow_shape(d: &mut Value, rows: usize, cols: usize) {
    if !d["표꼴"].is_object() { return; }
    for (key, n) in [("열", cols), ("줄", rows)] {
        let mut v = sizes(d, key);
        if v.is_empty() || v.len() >= n { continue; }
        let total: f64 = v.iter().sum();
        let avg = total / v.len() as f64;
        v.resize(n, avg);
        keep_total(&mut v, total);
        d["표꼴"][key] = json!(v);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shape_follows_cols_and_rows() {
        let mut d = json!({"표": [["a", "b"]], "표꼴": {"열": [10.0, 30.0], "줄": [6.0, 6.0]}, "셀꾸밈": {"0,1": {"bg": "#000000", "rt": []}}});
        shift_cells(&mut d, false, 2, 1);
        assert_eq!(d["표꼴"]["열"], json!([10.0, 15.0, 15.0]));
        assert_eq!(d["셀꾸밈"]["0,2"], json!({"bg": "#000000"}));
        shift_cells(&mut d, false, 0, -1);
        assert_eq!(d["표꼴"]["열"], json!([20.0, 20.0]));
        shift_cells(&mut d, true, 1, 1);
        assert_eq!(d["표꼴"]["줄"], json!([4.0, 4.0, 4.0]));
        shift_cells(&mut d, true, 0, -1);
        assert_eq!(d["표꼴"]["줄"], json!([4.0, 4.0]));
        grow_shape(&mut d, 2, 4);
        assert_eq!(d["표꼴"]["열"], json!([10.0, 10.0, 10.0, 10.0]));
        let old = d["표꼴"].clone();
        let mut n = json!({});
        keep_shape(&mut n, old, 3, 2);
        assert_eq!(n["표꼴"]["열"], json!([20.0, 20.0]));
        assert_eq!(n["표꼴"]["줄"].as_array().map(|a| a.len()), Some(3));
    }
    #[test]
    fn snap_rule_fills_free() {
        let mut p = fresh("t");
        let mut d = json!({"셀꾸밈": {"0,0": {"bg": "#2E6E79"}, "1,0": {"bg": "#00FF00"}, "2,0": {"fg": "#1C282C"}}});
        let used: std::collections::BTreeSet<usize> = [1usize, 2, 3, 4, 5, 6, 9].into_iter().collect();
        let (n, f) = snap_rule(&mut d, &mut p, &used, true);
        assert_eq!(n, 3);
        assert_eq!(f, vec![7]);
        assert_eq!(d["셀꾸밈"]["1,0"]["bg"], json!("$7"));
        assert_eq!(d["셀꾸밈"]["0,0"]["bg"], json!("$1"));
        assert_eq!(colors(&p)[6], "#00FF00");
    }
    #[test]
    fn cells_shift() {
        let mut d = json!({"표": [["a"]]});
        set_cells(&mut d, &[(1, 0), (2, 1)], "bg", &json!("$3"));
        assert!(cell_css(&d, 1, 0).contains("var(--c3)"));
        shift_cells(&mut d, true, 1, 1);
        assert!(cell_css(&d, 1, 0).is_empty() && cell_css(&d, 2, 0).contains("--c3") && cell_css(&d, 3, 1).contains("--c3"));
        shift_cells(&mut d, true, 2, -1);
        assert!(cell_css(&d, 2, 0).is_empty() && cell_css(&d, 2, 1).contains("--c3"));
        set_cells(&mut d, &[(2, 1)], "*", &Value::Null);
        assert!(d.get("셀꾸밈").is_none());
        assert!(check_cell(&json!({"bg": "$2", "al": "가운데"})).is_ok() && check_cell(&json!({"bg": "red"})).is_err());
    }
    use super::*;
    #[test]
    fn slot_css() {
        assert_eq!(slot("$3"), Some(3)); assert_eq!(slot("$11"), None); assert_eq!(slot("#fff"), None);
        assert_eq!(css("$10"), "var(--c10)"); assert_eq!(css("#123456"), "#123456");
    }
    #[test]
    fn migrate_keeps_look() {
        let mut sty: Map<String, Value> = serde_json::from_value(json!({"a": {"bg": "#2E6E79", "fg": "#FFFFFF"}, "b": {"bg": "#2e6e79", "sub": {"켬": true, "색": "#C98A12"}}})).unwrap();
        let mut dat: Map<String, Value> = serde_json::from_value(json!({"c": {"종류": "표", "줄색": ["#C98A12", ""]}})).unwrap();
        let mut styles = json!({"s1": {"bg": "#2E6E7A"}});
        let (p, changed, _) = migrate(&mut sty, &mut dat, &mut styles);
        let cols = colors(&p);
        assert_eq!(sty["a"]["fg"], "#FFFFFF"); // 종이색은 그대로
        let n = slot(sty["a"]["bg"].as_str().unwrap()).unwrap();
        assert_eq!(cols[n - 1], "#2E6E79");
        assert_eq!(sty["b"]["bg"], sty["a"]["bg"]);
        assert_eq!(styles["s1"]["bg"], sty["a"]["bg"]); // 아주 가까운 색은 하나로
        assert!(slot(sty["b"]["sub"]["색"].as_str().unwrap()).is_some());
        assert!(slot(dat["c"]["줄색"][0].as_str().unwrap()).is_some());
        assert_eq!(dat["c"]["줄색"][1], "");
        assert_eq!(changed, 5);
    }
    #[test]
    fn hex_by_bundle() {
        let mut p2 = fresh("프리셋 2"); p2["색"][0] = json!("#000000");
        let info = json!({"색프리셋": {"목록": [fresh("프리셋 1"), p2], "묶음": {"P2": 1}}});
        assert_eq!(hex(&info, "P1", "$1"), DEF[0]);
        assert_eq!(hex(&info, "P2", "$1"), "#000000");
        assert_eq!(hex(&info, "P2", "#ABCDEF"), "#ABCDEF");
    }
}
