//! v2.6.29 등록한 칸(내 견본)과 붙인 칸의 이어짐 — 작가 12-26 「기호 8자리의 어떤 문서 코드를 부여해서 … 0~Z의 36진수 코드로 8자리를 구성해서
//!   어느 등록칸에 몇번째 조각인지 인지할수 있게 … 이 코드가 실제 파일 이름을 지정하는것과 무관하게」 (작가공방 「컴포넌트를 한 번 고치면 쓴 곳이 모두 바뀌게」 승인)
//! - 붙인 칸 꾸밈 cn = 여덟 자리: 앞 다섯 자리 = 등록한 칸(만들 때 무작위), 뒤 세 자리 = 그 안의 조각 번호(36진수). 이름 · 파일 · 자리와 무관
//! - 견본(내견본.칸[i])에는 코드 · 조각([번호…], slots와 같은 차례) · 다음(다음 새 조각 번호) · 판(고친 횟수)
//! - 견본에서 조각을 빼도 남은 번호는 그대로, 뺀 번호는 다시 쓰지 않음
//! - 견본의 「앞」 = 앞 정의 몇 벌. 다른 문서나 잠긴 칸처럼 아직 옛 모양인 곳도 무엇을 따로 고쳤는지 가리려고 둠
//!   글은 담지 않고 같은지 견줄 지문만 둠 (고쳐서 없앤 글이 문서 파일에 남아 남에게 넘어가지 않게)
//! - 함께 바꾸기 = 앞 견본 · 새 견본 · 지금 칸 셋을 견줌(merge3): 견본에서 바뀐 값만, 그 칸에서 따로 고치지 않은 것만 옮김
use serde_json::{json, Value};
use std::collections::HashSet;

/// 붙인 칸의 코드를 적는 꾸밈 열쇠
pub const KEY: &str = "cn";
/// 견본과 견주지 않는 꾸밈 (칸마다 다른 앞뒤 순서 · 그룹 · 코드)
pub const OWN: [&str; 3] = ["z", "gp", KEY];
const DIG: &[u8; 36] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const HEADS: u64 = 60_466_176; // 36^5
pub const MAX_PIECE: i64 = 46_655; // 36^3 - 1

fn b36(mut n: u64, len: usize) -> String {
    let mut v = vec![b'0'; len];
    for c in v.iter_mut().rev() { *c = DIG[(n % 36) as usize]; n /= 36; }
    String::from_utf8(v).unwrap()
}
fn is36(s: &str) -> bool { s.bytes().all(|c| c.is_ascii_digit() || c.is_ascii_uppercase()) }
/// 여덟 자리 코드 → (견본, 조각)
pub fn split(code: &str) -> Option<(&str, &str)> { if code.len() == 8 && is36(code) { Some(code.split_at(5)) } else { None } }
pub fn of(sty: Option<&Value>) -> Option<(&str, &str)> { split(sty?.get(KEY)?.as_str()?) }
/// 새 견본 코드: 무작위(0~1), 이미 쓰는 것이면 다시
pub fn fresh(used: &HashSet<String>, mut rand: impl FnMut() -> f64) -> String {
    let mut n = (rand() * HEADS as f64) as u64 % HEADS;
    for i in 0.. { let c = b36(n, 5); if !used.contains(&c) { return c; } n = if i < 50 { (rand() * HEADS as f64) as u64 % HEADS } else { (n + 1) % HEADS }; }
    unreachable!()
}
/// 코드가 없던 예전 견본: 견본 번호(id)에서 늘 같은 코드가 나오게 (다른 PC의 같은 견본끼리 어긋나지 않게)
pub fn from_id(id: &str, used: &HashSet<String>) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in id.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
    let mut n = h % HEADS;
    loop { let c = b36(n, 5); if !used.contains(&c) { return c; } n = (n + 1) % HEADS; }
}

pub fn pieces(it: &Value) -> Vec<String> { it["조각"].as_array().map(|v| v.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default() }
fn slots_n(it: &Value) -> usize { it["slots"].as_array().map(|v| v.len()).unwrap_or(0) }
/// 견본에 코드 · 조각 번호가 온전한가
pub fn ready(it: &Value) -> bool { it["코드"].as_str().map(|c| c.len() == 5 && is36(c)).unwrap_or(false) && { let p = pieces(it); p.len() == slots_n(it) && p.iter().all(|x| x.len() == 3 && is36(x)) } }
/// 조각 번호 매기기: hint[i] = 이어받을 번호(없으면 새 번호). 다음 번호는 늘기만 함
pub fn number(it: &mut Value, hint: &[Option<String>]) {
    let mut next = it["다음"].as_i64().unwrap_or(1).max(1);
    for h in hint.iter().flatten() { if let Ok(n) = i64::from_str_radix(h, 36) { next = next.max(n + 1); } }
    let mut had = HashSet::new();
    let v: Vec<Value> = (0..slots_n(it)).map(|i| {
        if let Some(h) = hint.get(i).cloned().flatten().filter(|h| h.len() == 3 && is36(h)) { if had.insert(h.clone()) { return json!(h); } }
        let n = next; next += 1;
        json!(b36(n.min(MAX_PIECE) as u64, 3))
    }).collect();
    it["조각"] = Value::Array(v); it["다음"] = json!(next);
}

// ───────────────────────── 글의 지문 ─────────────────────────
const HEAD: &str = "⟦지문:";
const TAIL: &str = "⟧";
fn is_print(t: &str) -> bool { t.strip_prefix(HEAD).and_then(|x| x.strip_suffix(TAIL)).map(|x| x.len() == 16 && x.bytes().all(|c| c.is_ascii_hexdigit())).unwrap_or(false) }
fn print(t: &str) -> String {
    if t.is_empty() || is_print(t) { return t.into(); }
    let h = t.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("{}{:016x}{}", HEAD, h, TAIL)
}
/// 도형: 모양은 두고 글 · 레이어 이름 · 담긴 그림만 지문으로
fn seal_svg(s: &str) -> String {
    let (mut o, mut t) = (String::with_capacity(s.len()), s);
    while !t.is_empty() {
        let Some(i) = t.find('<') else { o += &seal_text(t); break };
        o += &seal_text(&t[..i]); t = &t[i..];
        if t.starts_with("<!") || t.starts_with("<?") { // 주석 같은 것은 통째로
            let end = if t.starts_with("<!--") { t.find("-->").map(|e| e + 3) } else if t.starts_with("<![CDATA[") { t.find("]]>").map(|e| e + 3) } else { t.find('>').map(|e| e + 1) }.unwrap_or(t.len());
            o += &print(&t[..end]); t = &t[end..]; continue;
        }
        // 태그의 끝 (따옴표 안의 > 는 지나침)
        let mut q = None; let mut end = t.len();
        for (j, c) in t.char_indices() { match q { Some(x) => if c == x { q = None; }, None => if c == '"' || c == '\'' { q = Some(c); } else if c == '>' { end = j + 1; break; } } }
        o += &seal_tag(&t[..end]); t = &t[end..];
    }
    o
}
fn seal_text(t: &str) -> String { if t.trim().is_empty() { t.into() } else { print(t) } }
fn seal_tag(t: &str) -> String {
    let (mut o, mut r) = (String::new(), t);
    while let Some(i) = r.find(['"', '\'']) {
        let c = r[i..].chars().next().unwrap(); let Some(n) = r[i + 1..].find(c) else { break };
        let key = r[..i].trim_end().trim_end_matches('=').trim_end().rsplit(|c: char| c.is_whitespace() || c == '<').next().unwrap_or("").to_ascii_lowercase();
        let v = &r[i + 1..i + 1 + n];
        let hide = key.starts_with("data-") || key.starts_with("aria-") || matches!(key.as_str(), "title" | "alt") || ((key == "href" || key == "xlink:href") && !v.starts_with('#'));
        o += &r[..=i]; o += &if hide { print(v) } else { v.to_string() }; o.push(c);
        r = &r[i + 2 + n..];
    }
    o + r
}
/// 값에 든 글을 모두 지문으로. 셈에 쓰는 갈래 이름만 그대로
pub fn seal(v: &Value) -> Value { seal_in(v, "") }
fn seal_in(v: &Value, key: &str) -> Value {
    match v {
        Value::String(t) => match key { "종류" | "k" | "par" => v.clone(), "svg" => json!(seal_svg(t)), _ => json!(print(t)) },
        Value::Array(x) => Value::Array(x.iter().map(|x| seal_in(x, key)).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), seal_in(x, k))).collect()),
        _ => v.clone(),
    }
}
/// 지문이 섞였나 (칸에 옮기면 안 되는 값)
pub fn sealed(v: &Value) -> bool { match v { Value::String(t) => t.contains(HEAD), Value::Array(x) => x.iter().any(sealed), Value::Object(o) => o.values().any(sealed), _ => false } }
/// 같은 글인가 (한쪽이 지문이어도)
pub fn same_text(a: &str, b: &str) -> bool {
    let f = |p: &str, x: &str| if is_print(p) { print(x) == p } else { p.contains(HEAD) && seal_svg(x) == p };
    a == b || f(a, b) || f(b, a)
}

// ───────────────────────── 견주기 ─────────────────────────
/// 같은 값인가 (1과 1.0, 없음과 null은 같음)
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => (x.as_f64().unwrap_or(0.0) - y.as_f64().unwrap_or(0.0)).abs() < 1e-6,
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        (Value::Object(x), Value::Object(y)) => x.iter().all(|(k, v)| same(v, y.get(k).unwrap_or(&Value::Null))) && y.iter().all(|(k, v)| v.is_null() || x.contains_key(k)),
        (Value::String(x), Value::String(y)) => same_text(x, y),
        _ => a == b,
    }
}
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Stat {
    /// 견본에서 바뀌었지만 이 칸에서 따로 고친 값이라 그대로 둔 수
    pub kept: usize,
}
/// 견본의 앞(b) → 뒤(n) 바뀜을 지금 칸(c)에: 칸에서 따로 고친 값은 남김
pub fn merge3(b: &Value, n: &Value, c: &Value, st: &mut Stat) -> Value {
    if same(b, n) || same(c, n) { return c.clone(); }
    if same(c, b) && !sealed(n) { return n.clone(); }
    match (b, n, c) {
        (Value::Object(_) | Value::Null, Value::Object(nn), Value::Object(cc)) => {
            let mut out = cc.clone();
            let mut keys: Vec<&String> = nn.keys().collect();
            if let Some(o) = b.as_object() { for k in o.keys() { if !nn.contains_key(k) { keys.push(k); } } }
            for k in keys {
                let g = |v: &Value| v.get(k).cloned().unwrap_or(Value::Null);
                let v = if k == "칸" { parts3(&g(b), &g(n), &g(c), st) } else { merge3(&g(b), &g(n), &g(c), st) };
                if v.is_null() { out.shift_remove(k); } else { out.insert(k.clone(), v); }
            }
            Value::Object(out)
        }
        (Value::Array(x), Value::Array(y), Value::Array(z)) if x.len() == y.len() && y.len() == z.len() => Value::Array((0..x.len()).map(|i| merge3(&x[i], &y[i], &z[i], st)).collect()),
        _ => { st.kept += 1; c.clone() }
    }
}
type Box4 = (String, [f64; 4]);
/// 앞 조각들과 뒤 조각들 짝짓기 → 뒤 조각마다 앞 조각 번호. 종류 차례가 그대로면 차례대로, 아니면 같은 종류끼리 많이 겹친 것부터
pub fn pair(old: &[Box4], new: &[Box4]) -> Vec<Option<usize>> {
    if old.len() == new.len() && old.iter().zip(new).all(|(a, b)| a.0 == b.0) { return (0..new.len()).map(Some).collect(); }
    let over = |a: &[f64; 4], b: &[f64; 4]| { let o = |i: usize| ((a[i] + a[i + 2]).min(b[i] + b[i + 2]) - a[i].max(b[i])).max(0.0); let i = o(0) * o(1); i / (a[2] * a[3] + b[2] * b[3] - i).max(1e-9) };
    let mut all: Vec<(f64, usize, usize)> = vec![];
    for (i, a) in old.iter().enumerate() { for (j, b) in new.iter().enumerate() { if a.0 == b.0 { let v = over(&a.1, &b.1); if v > 0.05 { all.push((v, i, j)); } } } }
    all.sort_by(|x, y| y.0.total_cmp(&x.0).then((x.1, x.2).cmp(&(y.1, y.2))));
    let (mut out, mut used) = (vec![None; new.len()], HashSet::new());
    for (_, i, j) in all { if out[j].is_none() && used.insert(i) { out[j] = Some(i); } }
    out
}
fn part_boxes(v: &[Value]) -> Vec<Box4> { let f = |v: &Value| v.as_f64().unwrap_or(0.0); v.iter().map(|p| (p["k"].as_str().unwrap_or("").to_string(), [f(&p["x"]), f(&p["y"]), f(&p["w"]), f(&p["h"])])).collect() }
/// 복합 칸의 안 조각들. 칸에서 나눔을 따로 바꿨으면 통째로 남김. 견본에서 뺀 조각이라도 칸에서 글 · 그림을 채웠으면 나눔을 그대로 둠
fn parts3(b: &Value, n: &Value, c: &Value, st: &mut Stat) -> Value {
    if same(b, n) || same(c, n) { return c.clone(); }
    if same(c, b) && !sealed(n) { return n.clone(); }
    let (Some(bv), Some(nv), Some(cv)) = (b.as_array(), n.as_array(), c.as_array()) else { st.kept += 1; return c.clone() };
    if bv.len() != cv.len() || bv.iter().zip(cv).any(|(x, y)| x["k"] != y["k"]) { st.kept += 1; return c.clone(); }
    let m = pair(&part_boxes(bv), &part_boxes(nv));
    if (0..bv.len()).any(|i| !m.contains(&Some(i)) && !same(&bv[i], &cv[i])) { st.kept += 1; return c.clone(); }
    Value::Array(nv.iter().zip(m).map(|(x, i)| match i { Some(i) => merge3(&bv[i], x, &cv[i], st), None => x.clone() }).collect())
}

// ───────────────────────── 자리 ─────────────────────────
const EPS: f64 = 0.06;
fn near(a: [f64; 2], b: [f64; 2]) -> bool { (a[0] - b[0]).abs() < EPS && (a[1] - b[1]).abs() < EPS }
/// 가장 많이 나온 점 (수가 같으면 원점에 가까운 것) → (점, 몇 번)
pub fn mode(v: &[[f64; 2]]) -> Option<([f64; 2], usize)> {
    v.iter().map(|p| (*p, v.iter().filter(|q| near(*p, **q)).count())).min_by(|a, b| b.1.cmp(&a.1).then((a.0[0].abs() + a.0[1].abs()).total_cmp(&(b.0[0].abs() + b.0[1].abs()))))
}
/// 붙인 칸 하나: 조각 번호 · 페이지 · 그룹 · 견본의 왼쪽 위가 있을 자리(칸 자리 − 견본 안 자리)
#[derive(Clone, Debug)]
pub struct Cell { pub key: String, pub piece: String, pub page: usize, pub gp: Option<String>, pub org: [f64; 2] }
/// 붙인 칸들을 「한 번 붙인 것」끼리 나눔 (번호들)
pub fn places(cells: &[Cell]) -> Vec<Vec<usize>> {
    let mut by: std::collections::BTreeMap<(usize, Option<&str>), Vec<usize>> = Default::default();
    for (i, c) in cells.iter().enumerate() { by.entry((c.page, c.gp.as_deref())).or_default().push(i); }
    let mut out = vec![];
    for ((_, gp), v) in by {
        let mut had = HashSet::new();
        if gp.is_some() && v.iter().all(|i| had.insert(&cells[*i].piece)) { out.push(v); continue; }
        let mut g: Vec<Vec<usize>> = vec![];
        // 같은 자리끼리 찾을 때 모든 묶음을 훑지 않게 (한 페이지에 많이 붙인 문서)
        let mut at: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
        for i in v {
            let o = cells[i].org;
            let (x, y) = ((o[0] / EPS).floor() as i64, (o[1] / EPS).floor() as i64);
            let hit = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (x + dx, y + dy))).filter_map(|k| at.get(&k)).flatten().copied()
                .find(|j| near(cells[g[*j][0]].org, o) && g[*j].iter().all(|k| cells[*k].piece != cells[i].piece));
            match hit { Some(j) => g[j].push(i), None => { at.entry((x, y)).or_default().push(g.len()); g.push(vec![i]); } }
        }
        out.extend(g);
    }
    out
}

// ───────────────────────── 견본의 앞 정의 ─────────────────────────
const DEF: [&str; 6] = ["판", "slots", "dat", "sty", "속", "조각"];
const KEEP: usize = 8;
const KEEP_BYTES: usize = 400_000;
pub fn rev(it: &Value) -> i64 { it["판"].as_i64().unwrap_or(1) }
pub fn def_of(it: &Value) -> Value { let mut o = serde_json::Map::new(); for k in DEF { if !it[k].is_null() { o.insert(k.into(), it[k].clone()); } } o.insert("판".into(), json!(rev(it))); Value::Object(o) }
pub fn same_def(a: &Value, b: &Value) -> bool { DEF.iter().skip(1).all(|k| same(&a[*k], &b[*k])) }
fn hist(it: &mut Value, mut d: Value) {
    let hide = |d: &mut Value| for k in ["dat", "sty", "속"] { if !d[k].is_null() { d[k] = seal(&d[k]); } };
    let mut v = it["앞"].as_array().cloned().unwrap_or_default();
    v.iter_mut().for_each(hide);
    if v.iter().any(|x| rev(x) == rev(&d) && same_def(x, &d)) { it["앞"] = Value::Array(v); return; }
    hide(&mut d);
    v.push(d); v.sort_by_key(rev);
    while v.len() > KEEP || (v.len() > 1 && v.iter().map(|x| x.to_string().len()).sum::<usize>() > KEEP_BYTES) { v.remove(0); }
    it["앞"] = Value::Array(v);
}
/// 견본을 고침: 앞 정의를 남기고 판을 올림 (정의가 그대로면 그대로)
pub fn revise(old: &Value, new: &mut Value) {
    if !old["앞"].is_null() { new["앞"] = old["앞"].clone(); }
    if same_def(old, new) { new["판"] = json!(rev(old)); return; }
    new["판"] = json!(rev(old) + 1);
    hist(new, def_of(old));
}
/// 견줄 정의들: 지금 것부터 앞으로. since = 이 문서가 따르는 가장 오랜 판 (모르면 모두)
pub fn defs(it: &Value, since: Option<i64>) -> Vec<Value> {
    let mut v = vec![def_of(it)];
    for d in it["앞"].as_array().into_iter().flatten().rev() { if since.map(|s| rev(d) >= s).unwrap_or(true) { v.push(d.clone()); } }
    v
}
/// 그 판의 정의. 같은 번호가 둘이면(두 PC에서 따로 고침) 둘 다, 이제 모르는 판이면 지금 정의
pub fn def_at(it: &Value, r: i64) -> Vec<Value> {
    let v: Vec<Value> = if r >= rev(it) { vec![] } else { it["앞"].as_array().into_iter().flatten().filter(|d| rev(d) == r).cloned().collect() };
    if v.is_empty() { vec![def_of(it)] } else { v }
}
/// 같은 견본을 두 창에서 따로 고침: 지금 쓰는 쪽(mine)이 남고, 둘의 앞 모양을 모두 기억
pub fn win(mine: &mut Value, other: &Value) {
    if same_def(mine, other) { mine["판"] = json!(rev(mine).max(rev(other))); return; }
    let (m, o) = (mine.clone(), other.clone());
    if rev(&o) >= rev(&m) { mine["판"] = json!(rev(&o) + 1); hist(mine, def_of(&m)); }
    hist(mine, def_of(&o));
    for x in o["앞"].as_array().into_iter().flatten() { if !same_def(x, &def_of(mine)) { hist(mine, x.clone()); } }
    mine["다음"] = json!(m["다음"].as_i64().unwrap_or(1).max(o["다음"].as_i64().unwrap_or(1)));
}
/// 문서에 든 견본(doc)을 이 PC의 같은 견본(mine)에 합침 → 이 문서의 칸이 따르는 판. 더 새로 고친 쪽이 남음
pub fn absorb(mine: &mut Value, doc: &Value) -> Option<i64> {
    if !ready(mine) || !ready(doc) || mine["코드"] != doc["코드"] { return None; }
    let (m, d) = (mine.clone(), doc.clone());
    let olds = |it: &Value| it["앞"].as_array().cloned().unwrap_or_default();
    if same_def(&m, &d) { mine["판"] = json!(rev(&m).max(rev(&d))); }
    else if rev(&d) > rev(&m) { *mine = d.clone(); hist(mine, def_of(&m)); }
    else {
        // 같은 판 번호인데 서로 다르게 고침: 이 PC 것이 뒤에 온 것으로
        if rev(&d) == rev(&m) { mine["판"] = json!(rev(&m) + 1); hist(mine, def_of(&m)); }
        hist(mine, def_of(&d));
    }
    for x in olds(&m).into_iter().chain(olds(&d)) { if !same_def(&x, &def_of(mine)) { hist(mine, x); } }
    mine["다음"] = json!(m["다음"].as_i64().unwrap_or(1).max(d["다음"].as_i64().unwrap_or(1)));
    if let Some(o) = mine.as_object_mut() { o.shift_remove("따름"); }
    Some(if same_def(mine, doc) { rev(mine) } else { rev(doc) })
}
/// 글 없이 등록한 견본인가 (글 · 표 내용에는 뜻이 없음)
pub fn textless(d: &Value) -> bool { !d["속"]["txt"].as_array().map(|v| v.iter().any(|x| x.is_string())).unwrap_or(false) }
/// 글 없는 견본의 빈 글 · 빈 표가 쓴 곳의 글을 지우지 않게, 새 자료의 그 자리에 앞 자료 것을 넣음
pub fn mute(b: &Value, n: &Value) -> Value {
    let mut out = n.clone();
    if !b.is_object() || !n.is_object() || b["종류"] != n["종류"] { return out; }
    let put = |out: &mut Value, from: &Value, k: &str| match from.get(k) { Some(v) => out[k] = v.clone(), None => { if let Some(o) = out.as_object_mut() { o.shift_remove(k); } } };
    for k in ["표", "항목", "파일", "시트"] { if k != "표" && k != "항목" || n[k].as_array().map(|v| v.is_empty()).unwrap_or(false) { put(&mut out, b, k); } }
    if let (Some(x), Some(y)) = (b["칸"].as_array(), n["칸"].as_array()) {
        let m = pair(&part_boxes(x), &part_boxes(y));
        for (j, i) in m.iter().enumerate() { if let Some(i) = i { if y[j]["text"].as_str().unwrap_or("").is_empty() { put(&mut out["칸"][j], &x[*i], "text"); put(&mut out["칸"][j], &x[*i], "rt"); } } }
    }
    out
}
// ───────────────────────── 글은 그대로 ─────────────────────────
/// 견본을 고칠 때 앞 견본과 달라진 글
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Talk {
    /// 있던 자리의 글 (앞, 뒤)
    pub said: Vec<(String, String)>,
    /// 새로 더한 칸 · 조각에 든 글
    pub added: Vec<String>,
    /// 도형의 글 수가 달라져 도형과 나눌 수 없음 (도형과 함께 바뀜)
    pub drawn: bool,
}
impl Talk { pub fn any(&self) -> bool { !self.said.is_empty() || !self.added.is_empty() } }
fn st(v: &Value) -> &str { v.as_str().unwrap_or("") }
fn put(n: &mut Value, b: &Value, k: &str) { match b.get(k) { Some(v) => n[k] = v.clone(), None => { if let Some(o) = n.as_object_mut() { o.shift_remove(k); } } } }
/// 「글 없이」 담으면 비는 자료에 내용이 있나 (글 칸은 비어도 표 · 일정 · 복합 칸에 글이 든 견본)
pub fn wordy(d: &Value) -> bool {
    !textless(d) || d["dat"].as_array().into_iter().flatten().any(|x| match st(&x["종류"]) {
        "면적표" | "개요" => x["표"].as_array().is_some_and(|v| !v.is_empty()),
        "타임라인" => x["항목"].as_array().is_some_and(|v| !v.is_empty()),
        "복합" => x["칸"].as_array().into_iter().flatten().any(|p| !st(&p["text"]).trim().is_empty()),
        _ => false,
    })
}
/// 새 정의의 글을 앞 견본 것으로 되돌림 (모양만 바꾸기). 새로 더한 자리의 글은 비움. 돌려줌 = 무엇이 달랐나
pub fn keep_text(old: &Value, new: &mut Value) -> Talk {
    let (mut t, ps, qs, bare) = (Talk::default(), pieces(old), pieces(new), textless(new));
    for (j, q) in qs.iter().enumerate() {
        let i = ps.iter().position(|p| p == q);
        if !bare {
            let y = st(&new["속"]["txt"][j]).to_string();
            match i {
                Some(i) => { let x = st(&old["속"]["txt"][i]).to_string(); if !same_text(&x, &y) { for k in ["txt", "rt"] { let v = old["속"][k][i].clone(); if new["속"][k][j] != v { new["속"][k][j] = v; } } t.said.push((x, y)); } }
                None => if !y.trim().is_empty() { t.added.push(y); new["속"]["txt"][j] = json!(""); if !new["속"]["rt"][j].is_null() { new["속"]["rt"][j] = Value::Null; } }
            }
        }
        if new["dat"][j].is_object() { let b = i.map(|i| old["dat"][i].clone()).unwrap_or(Value::Null); keep_dat(&b, &mut new["dat"][j], bare, &mut t); }
    }
    t
}
fn grid_dims(v: &Value) -> Vec<usize> { v.as_array().into_iter().flatten().map(|r| r.as_array().map(|c| c.len()).unwrap_or(0)).collect() }
fn leaves(v: &Value, o: &mut Vec<String>) { match v { Value::String(t) => o.push(t.clone()), Value::Array(x) => x.iter().for_each(|x| leaves(x, o)), Value::Object(m) => m.iter().filter(|(k, _)| *k != "id").for_each(|(_, x)| leaves(x, o)), _ => {} } }
/// 앞뒤 글에서 처음 다른 것
fn first_diff(a: &Value, b: &Value) -> (String, String) {
    let (mut x, mut y) = (vec![], vec![]); leaves(a, &mut x); leaves(b, &mut y);
    let i = (0..x.len().max(y.len())).find(|i| x.get(*i) != y.get(*i)).unwrap_or(0);
    (x.get(i).cloned().unwrap_or_default(), y.get(i).cloned().unwrap_or_default())
}
fn keep_dat(b: &Value, n: &mut Value, bare: bool, t: &mut Talk) {
    if same(b, n) { return; }
    let null = Value::Null;
    let b = if b.is_object() && b["종류"] == n["종류"] { b } else { &null };
    let mut kept = false;
    for k in ["표", "항목"] {
        let empty = n[k].as_array().map(|v| v.is_empty()).unwrap_or(true);
        if same(&b[k], &n[k]) || (empty && (bare || b.is_null())) { continue; }
        if b.is_null() {
            let mut l = vec![]; leaves(&n[k], &mut l);
            if let Some(x) = l.into_iter().find(|x| !x.trim().is_empty()) { t.added.push(x); }
            if k == "표" { for c in n[k].as_array_mut().into_iter().flatten().filter_map(|r| r.as_array_mut()).flatten() { *c = json!(""); } } else { n[k] = json!([]); }
            for f in ["파일", "시트", "손봄"] { put(n, &null, f); }
            continue;
        }
        t.said.push(first_diff(&b[k], &n[k]));
        // 줄 · 열 수가 달라진 표는 줄마다의 꾸밈이 어긋나므로 통째로 앞의 것
        if k == "표" && grid_dims(&b[k]) != grid_dims(&n[k]) { *n = b.clone(); return; }
        put(n, b, k); kept = true;
    }
    if kept { for f in ["파일", "시트", "손봄"] { put(n, b, f); } }
    if !b.is_null() && n["주"].is_string() && !same(&b["주"], &n["주"]) { t.said.push((st(&b["주"]).into(), st(&n["주"]).into())); put(n, b, "주"); }
    if let Some(y) = n["칸"].as_array().cloned() {
        let x = b["칸"].as_array().cloned().unwrap_or_default();
        for (j, i) in pair(&part_boxes(&x), &part_boxes(&y)).into_iter().enumerate() {
            let (p, new) = (i.map(|i| &x[i]).unwrap_or(&null), st(&y[j]["text"]).to_string());
            if same_text(st(&p["text"]), &new) || (bare && new.is_empty()) { continue; }
            if i.is_some() { t.said.push((st(&p["text"]).into(), new)); } else if !new.trim().is_empty() { t.added.push(new); }
            for f in ["text", "rt"] { put(&mut n["칸"][j], p, f); }
            if i.is_none() { n["칸"][j]["text"] = json!(""); }
        }
    }
    if let Some(y) = n["svg"].as_str().map(String::from) {
        let x = st(&b["svg"]);
        let (p, q) = (svg_words(x), svg_words(&y));
        let w = |v: &Vec<(bool, &str)>| v.iter().filter(|s| s.0).map(|s| s.1.to_string()).collect::<Vec<_>>();
        let (a, z) = (w(&p), w(&q));
        if a == z || (x.is_empty() && z.is_empty()) { return; }
        if a.len() != z.len() { t.drawn = !z.is_empty(); return; }
        if let Some(i) = (0..a.len()).find(|i| a[*i] != z[*i]) { t.said.push((plain(&a[i]), plain(&z[i]))); }
        let mut it = a.iter();
        n["svg"] = json!(q.iter().map(|s| if s.0 { it.next().map(|x| x.as_str()).unwrap_or(s.1) } else { s.1 }).collect::<String>());
    }
}
fn plain(t: &str) -> String { t.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&") }
/// 도형을 꼬리표와 글로 나눔 (글인가, 조각)
fn svg_words(s: &str) -> Vec<(bool, &str)> {
    let (mut o, mut r, mut css) = (vec![], s, false);
    while !r.is_empty() {
        let i = r.find('<').unwrap_or(r.len());
        if i > 0 { o.push((!css && !r[..i].trim().is_empty(), &r[..i])); r = &r[i..]; continue; }
        let e = r.find('>').map(|e| e + 1).unwrap_or(r.len());
        css = r.starts_with("<style"); o.push((false, &r[..e])); r = &r[e..];
    }
    o
}
/// 견본 칸 자리(격자)로 조각 짝짓기 → 이어받을 번호
pub fn hints(old: &Value, new: &Value) -> Vec<Option<String>> {
    let b = |it: &Value| -> Vec<Box4> { it["slots"].as_array().into_iter().flatten().map(|s| { let f = |i: usize| s[i].as_f64().unwrap_or(0.0); (s[0].as_str().unwrap_or("").to_string(), [f(1), f(3), f(2), f(4)]) }).collect() };
    let p = pieces(old);
    pair(&b(old), &b(new)).into_iter().map(|i| i.and_then(|i| p.get(i).cloned())).collect()
}

#[cfg(test)]
mod t {
    use super::*;
    fn m(b: Value, n: Value, c: Value) -> (Value, usize) { let mut s = Stat::default(); let v = merge3(&b, &n, &c, &mut s); (v, s.kept) }
    #[test] fn codes() {
        assert_eq!(b36(0, 3), "000"); assert_eq!(b36(46_655, 3), "ZZZ"); assert_eq!(b36(36, 5), "00010");
        assert_eq!(split("A1B2C00Z"), Some(("A1B2C", "00Z")));
        for bad in ["", "A1B2C00", "a1b2c001", "A1B2C-01", "가나가"] { assert!(split(bad).is_none(), "{}", bad); }
        // 겹치면 다시
        let mut r = [0.5, 0.5, 0.25].into_iter();
        let first = fresh(&HashSet::new(), || 0.5);
        assert_ne!(fresh(&HashSet::from([first.clone()]), || r.next().unwrap()), first);
        // 무작위가 늘 같은 수를 내도 멈추지 않음
        assert_ne!(fresh(&HashSet::from([first.clone()]), || 0.5), first);
        assert_eq!(from_id("u123", &HashSet::new()), from_id("u123", &HashSet::new()));
        assert_ne!(from_id("u123", &HashSet::from([from_id("u123", &HashSet::new())])), from_id("u123", &HashSet::new()));
    }
    #[test] fn text_stays_when_only_shape_changes() {
        let d = |t: &str, bg: &str| json!({"slots": [["txt"], ["mix"], ["tbl"], ["txt"]], "조각": ["001", "002", "003", "004"], "sty": [{"bg": bg}, null, null, null],
            "dat": [null, {"종류": "복합", "간격": if bg == "a" { 1 } else { 3 }, "칸": [{"k": "txt", "x": 0, "y": 0, "w": 1, "h": 1, "text": t}]}, {"종류": "표", "표": [[t, "b"]], "줄색": [bg]}, {"종류": "도형", "svg": format!("<g fill=\"{bg}\"><style>.{bg}{{}}</style><text>{t}</text></g>")}],
            "속": {"txt": [t, null, null, null], "rt": [if t == "앞" { Value::Null } else { json!([{"t": t, "b": true}]) }, null, null, null], "lab": ["가", "나", "다", "라"]}});
        let (old, mut new) = (d("앞", "a"), d("뒤", "z"));
        let t = keep_text(&old, &mut new);
        assert_eq!(t.said, vec![("앞".to_string(), "뒤".to_string()); 4]); assert!(t.added.is_empty() && !t.drawn);
        assert!(!new.to_string().contains("뒤"), "{new}"); assert_eq!((&new["sty"][0]["bg"], &new["dat"][1]["간격"], &new["dat"][2]["줄색"]), (&json!("z"), &json!(3), &json!(["z"])));
        assert_eq!(new["dat"][3]["svg"], "<g fill=\"z\"><style>.z{}</style><text>앞</text></g>");
        // 모양만 다르면 아무것도 알리지 않음
        let mut same = d("앞", "z"); assert!(!keep_text(&old, &mut same).any()); assert_eq!(same, d("앞", "z"));
        // 새로 더한 칸의 글은 비우고 알림. 도형에 글을 더하면 도형과 함께
        let mut more = d("앞", "a"); more["조각"] = json!(["001", "002", "003", "005"]); more["속"]["txt"][3] = json!("새 글"); more["dat"][3] = json!({"종류": "도형", "svg": "<text>하나</text><text>둘</text>"});
        let t = keep_text(&old, &mut more); assert_eq!((t.added, t.said.len(), t.drawn), (vec!["새 글".to_string()], 0, true)); assert_eq!(more["속"]["txt"][3], "");
        // 줄 수가 달라진 표는 통째로 앞의 것
        let mut rows = d("앞", "z"); rows["dat"][2]["표"] = json!([["앞", "b"], ["c", "d"]]);
        assert_eq!(keep_text(&old, &mut rows).said, vec![(String::new(), "c".to_string())]); assert_eq!(rows["dat"][2], old["dat"][2]);
        assert!(wordy(&old)); assert!(!wordy(&json!({"속": {"txt": [null]}, "dat": [{"종류": "면적표", "표": []}]}))); assert!(wordy(&json!({"dat": [{"종류": "면적표", "표": [["a"]]}]})));
    }
    #[test] fn piece_numbers_stay() {
        let mut it = json!({"코드": "A1B2C", "slots": [[], [], []]});
        assert!(!ready(&it));
        number(&mut it, &[]);
        assert_eq!(pieces(&it), ["001", "002", "003"]); assert!(ready(&it));
        // 둘째를 빼고 하나를 더함: 남은 번호 그대로, 뺀 번호는 다시 쓰지 않음
        let mut two = json!({"코드": "A1B2C", "slots": [[], [], []], "다음": it["다음"]});
        number(&mut two, &[Some("001".into()), Some("003".into()), None]);
        assert_eq!(pieces(&two), ["001", "003", "004"]);
        // 마지막 것을 빼도 그 번호는 다시 나오지 않음
        let mut three = json!({"slots": [[], []], "다음": two["다음"]});
        number(&mut three, &[Some("001".into()), None]);
        assert_eq!(pieces(&three), ["001", "005"]);
        // 같은 조각을 둘 고른 때
        let mut dup = json!({"slots": [[], []], "다음": 2}); number(&mut dup, &[Some("001".into()), Some("001".into())]);
        assert_eq!(pieces(&dup), ["001", "002"]);
    }
    #[test] fn own_values_win() {
        let b = json!({"bg": "#FFF", "fs": 9, "fw": true});
        let n = json!({"bg": "#000", "fs": 9.0, "ls": 5});
        assert_eq!(m(b.clone(), n.clone(), b.clone()), (n.clone(), 0));
        // 바탕을 따로 고친 칸: 바탕은 남고 나머지는 따라 바뀜
        assert_eq!(m(b.clone(), n.clone(), json!({"bg": "#F00", "fs": 9, "fw": true, "op": 50})), (json!({"bg": "#F00", "fs": 9, "op": 50, "ls": 5}), 1));
        // 견본에서 안 바뀐 것은 세지 않음
        assert_eq!(m(b.clone(), b.clone(), json!({"bg": "#F00"})), (json!({"bg": "#F00"}), 0));
        // 이미 새 견본과 같음
        assert_eq!(m(b, n.clone(), n.clone()), (n, 0));
    }
    #[test] fn table_cells() {
        let b = json!({"종류": "표", "표": [["이름", ""], ["수", "1"]]});
        let n = json!({"종류": "표", "표": [["이름표", ""], ["수", "2"]]});
        let c = json!({"종류": "표", "표": [["이름", "홍"], ["수", "7"]]});
        assert_eq!(m(b.clone(), n, c.clone()), (json!({"종류": "표", "표": [["이름표", "홍"], ["수", "7"]]}), 1));
        // 줄 수가 다르면 칸 것을 그대로
        assert_eq!(m(b, json!({"종류": "표", "표": [["이름", ""]]}), c.clone()), (c, 1));
    }
    fn p(k: &str, x: f64, w: f64, t: &str) -> Value { json!({"k": k, "x": x, "y": 0.0, "w": w, "h": 1.0, "text": t}) }
    #[test] fn inner_parts() {
        let b = json!({"칸": [p("img", 0.0, 0.5, ""), p("txt", 0.5, 0.5, "글")]});
        let mut c = b.clone(); c["칸"][0]["src"] = json!("그림7"); c["칸"][1]["text"] = json!("내 글");
        // 폭만 바꿈: 넣은 그림 · 글은 남음
        let (v, k) = m(b.clone(), json!({"칸": [p("img", 0.0, 0.7, ""), p("txt", 0.7, 0.3, "글")]}), c.clone());
        assert_eq!((v["칸"][0]["src"].clone(), v["칸"][0]["w"].clone(), v["칸"][1]["text"].clone(), v["칸"][1]["x"].clone(), k), (json!("그림7"), json!(0.7), json!("내 글"), json!(0.7), 0));
        // 조각을 더함
        let (v, _) = m(b.clone(), json!({"칸": [p("img", 0.0, 0.5, ""), p("cap", 0.5, 0.2, "새"), p("txt", 0.7, 0.3, "글")]}), c.clone());
        assert_eq!((v["칸"].as_array().unwrap().len(), v["칸"][0]["src"].clone(), v["칸"][1]["text"].clone(), v["칸"][2]["text"].clone()), (3, json!("그림7"), json!("새"), json!("내 글")));
        // 그림을 채운 조각을 견본에서 뺌: 채운 것을 잃지 않게 그대로
        assert_eq!(m(b.clone(), json!({"칸": [p("txt", 0.0, 1.0, "글")]}), c.clone()), (c, 1));
        let (v, _) = m(b.clone(), json!({"칸": [p("txt", 0.0, 1.0, "글")]}), b); assert_eq!(v["칸"].as_array().unwrap().len(), 1);
    }
    #[test] fn pairs() {
        let b = |k: &str, x: f64| (k.to_string(), [x, 0.0, 1.0, 1.0]);
        assert_eq!(pair(&[b("txt", 0.0), b("txt", 1.0)], &[b("txt", 5.0), b("txt", 6.0)]), [Some(0), Some(1)]);
        assert_eq!(pair(&[b("txt", 0.0), b("txt", 1.0), b("img", 2.0)], &[b("txt", 1.0), b("img", 2.0)]), [Some(1), Some(2)]);
        assert_eq!(pair(&[b("txt", 0.0)], &[b("img", 0.0), b("txt", 0.2)]), [None, Some(0)]);
    }
    fn cell(k: &str, piece: &str, page: usize, gp: Option<&str>, o: [f64; 2]) -> Cell { Cell { key: k.into(), piece: piece.into(), page, gp: gp.map(|x| x.into()), org: o } }
    #[test] fn which_place() {
        let v = [cell("a", "001", 0, Some("그룹 1"), [10.0, 10.0]), cell("b", "002", 0, Some("그룹 1"), [40.0, 10.0]), // 하나를 옮겼어도 그룹이면 한 곳
            cell("c", "001", 0, None, [50.0, 50.0]), cell("d", "002", 0, None, [50.02, 50.0]), cell("e", "001", 0, None, [90.0, 50.0]), cell("f", "001", 1, None, [50.0, 50.0]),
            cell("g", "001", 2, Some("그룹 9"), [0.0, 0.0]), cell("h", "002", 2, Some("그룹 9"), [0.0, 0.0]), cell("i", "001", 2, Some("그룹 9"), [60.0, 0.0]), cell("j", "002", 2, Some("그룹 9"), [60.0, 0.0])]; // 둘을 한 그룹으로 묶음
        let mut r: Vec<String> = places(&v).iter().map(|g| g.iter().map(|i| v[*i].key.as_str()).collect()).collect(); r.sort();
        assert_eq!(r, ["ab", "cd", "e", "f", "gh", "ij"]);
        assert_eq!(mode(&[[5.0, 0.0], [0.0, 0.0], [5.01, 0.0]]).map(|m| (m.0[0].round(), m.1)), Some((5.0, 2)));
        assert_eq!(mode(&[[5.0, 0.0], [0.0, 0.0]]), Some(([0.0, 0.0], 1)));
    }
    fn it(bg: &str, rev: i64) -> Value { json!({"id": "u1", "코드": "A1B2C", "조각": ["001"], "다음": 2, "판": rev, "slots": [["txt", 0, 1, 0, 1]], "sty": [{"bg": bg}]}) }
    #[test] fn history() {
        let old = it("#111", 1);
        let mut n = it("#222", 1); revise(&old, &mut n);
        assert_eq!((rev(&n), defs(&n, None).len(), defs(&n, Some(2)).len()), (2, 2, 1));
        let mut same = it("#222", 1); revise(&n, &mut same); assert_eq!((rev(&same), defs(&same, None).len()), (2, 2)); // 그대로 저장
        let mut x = n; for i in 0..20 { let mut y = it(&format!("#{}", i), 1); revise(&x, &mut y); x = y; }
        assert_eq!(defs(&x, None).len(), KEEP + 1); assert_eq!(rev(&defs(&x, None)[1]), rev(&x) - 1);
    }
    #[test] fn other_pc() {
        // 문서가 옛 판: 이 PC 것이 남고, 문서는 옛 판을 따름
        let mut mine = it("#222", 3); assert_eq!(absorb(&mut mine, &it("#111", 1)), Some(1)); assert_eq!((rev(&mine), defs(&mine, Some(1)).len()), (3, 2));
        // 문서가 새 판: 문서 것으로
        let mut mine = it("#111", 1); assert_eq!(absorb(&mut mine, &it("#222", 3)), Some(3)); assert_eq!((rev(&mine), mine["sty"][0]["bg"].clone()), (3, json!("#222")));
        // 따로 고친 같은 번호: 둘 다 앎
        let mut mine = it("#111", 2); assert_eq!(absorb(&mut mine, &it("#222", 2)), Some(2)); assert_eq!((rev(&mine), def_at(&mine, 2).len(), def_at(&mine, 1).len(), rev(&def_at(&mine, 1)[0])), (3, 2, 1, 3));
        let mut mine = it("#111", 2); assert_eq!(absorb(&mut mine, &it("#111", 5)), Some(5)); assert_eq!(rev(&mine), 5);
        let mut other = it("#111", 1); other["코드"] = json!("ZZZZZ"); assert_eq!(absorb(&mut mine, &other), None);
    }
    #[test] fn without_text() {
        let b = json!({"종류": "면적표", "표": [["1층", "10"]], "옵션": {"합계": true}});
        let n = json!({"종류": "면적표", "표": [], "옵션": {"합계": false}});
        assert_eq!(mute(&b, &n), json!({"종류": "면적표", "표": [["1층", "10"]], "옵션": {"합계": false}}));
        let v = mute(&json!({"종류": "복합", "칸": [p("txt", 0.0, 1.0, "글")]}), &json!({"종류": "복합", "칸": [p("txt", 0.0, 0.5, "")]}));
        assert_eq!((v["칸"][0]["text"].clone(), v["칸"][0]["w"].clone()), (json!("글"), json!(0.5)));
        assert!(textless(&json!({"속": {"txt": [null]}}))); assert!(!textless(&json!({"속": {"txt": ["가"]}})));
    }
    #[test] fn old_shapes_keep_no_words() {
        let def = |t: &str, svg: &str| { let mut x = it("#111", 1); x["속"] = json!({"txt": [t], "rt": [[{"t": t, "b": true}]], "lab": ["비밀이름"], "mm": [null]}); x["dat"] = json!([{"종류": "도형", "par": "none", "vb": [0, 0, 10, 10], "svg": svg, "표": [["비밀표", ""]], "칸": [p("txt", 0.0, 1.0, "비밀조각")]}]); x };
        let svg = r##"<g data-name="비밀 > 층"><!-- 비밀말 --><text x="1" fill="#abc">비밀글</text><image href="data:image/png;base64,AAAA"/><use href="#a"/></g>"##;
        let old = def("비밀본문", svg); let mut n = def("새글", "<g></g>"); revise(&old, &mut n);
        let t = n["앞"].to_string(); assert!(!t.contains("비밀") && !t.contains("AAAA"), "{}", t); assert!(t.contains("fill=") && t.contains("#abc") && t.contains("##a") == false && t.contains("#a"));
        // 지문만으로도 같은지 앎
        let b = &def_at(&n, 1)[0]; assert!(same_def(b, &old) && same_def(&old, b) && !same_def(b, &n)); assert!(!same_text(b["속"]["txt"][0].as_str().unwrap(), "비밀본무"));
        // 셋 견주기: 그대로인 칸은 바뀌고, 고친 칸은 남고, 지문은 절대 옮겨지지 않음
        let (v, k) = m(b["dat"][0].clone(), n["dat"][0].clone(), old["dat"][0].clone()); assert_eq!((v["svg"].clone(), k), (json!("<g></g>"), 0));
        let mut c = old["dat"][0].clone(); c["표"][0][0] = json!("내 표");
        let mut to = old["dat"][0].clone(); to["vb"][2] = json!(20); to["표"] = json!([]); to["칸"][0]["text"] = json!(""); to["칸"][0]["w"] = json!(0.5);
        for c in [c, old["dat"][0].clone()] { let (v, _) = m(b["dat"][0].clone(), mute(&b["dat"][0], &to), c.clone()); assert!(!sealed(&v), "{}", v); assert_eq!((&v["표"], &v["칸"][0]["text"], &v["칸"][0]["w"], &v["vb"][2]), (&c["표"], &json!("비밀조각"), &json!(0.5), &json!(20))); }
    }
    #[test] fn two_windows() {
        let old = it("#111", 1); let (mut a, mut b) = (it("#222", 1), it("#333", 1)); revise(&old, &mut a); revise(&old, &mut b);
        win(&mut b, &a); assert_eq!((rev(&b), b["sty"][0]["bg"].clone(), def_at(&b, 2).len(), def_at(&b, 1).len()), (3, json!("#333"), 2, 1));
        let mut c = b.clone(); win(&mut c, &b); assert_eq!(c, b);
    }
}
