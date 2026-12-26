//! v2.6.29 등록한 칸을 고치면 붙여 둔 곳도 함께 (작가공방 승인 12-26 「컴포넌트를 한 번 고치면 쓴 곳이 모두 바뀌게」)
//! - 코드 · 견주기 · 합치기의 셈은 pas_core::comp, 여기는 화면의 칸에 옮기는 일
//! - 견본을 고친 뒤 부르는 함수는 save_item 하나 (칸 등록 · 견본 만들기 · 편집 창이 같이 씀)
//! - 쓴 곳이 있으면 몇 곳인지 먼저 묻고, 「바꾸기」를 누른 뒤에만 견본과 쓴 곳을 함께 고침 (취소하면 견본도 그대로)
//! - 잠긴 칸이 든 곳은 통째로 건너뜀. 그 뒤에 잠금을 풀고 「지금 견본에 맞추기」를 누르면 됨
//!   어느 판의 모양인지는 건너뛴 그 칸들만 이름표로 기억함 (나머지는 늘 지금 판 → 앞 판과 우연히 같게 고친 것을 덮지 않음)
//! - 견본에서 뺀 조각은 손댄 흔적이 하나도 없을 때만 지움. 조금이라도 모르겠으면 남기고 이음만 끊음
use super::*;
use super::words as w;
use pas_core::comp as c;

struct Rec { idx: usize, h0: String, h1: String, code: String, uid: String, item: [Value; 2], follow: [Option<Fol>; 2] }
/// 이 문서의 칸이 견본의 어느 판을 따르나: 판 = 목록에 없는 칸, 곳 = 앞 판에 남은 칸(이름표 → 판)
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
struct Fol { #[serde(rename = "판")] rev: i64, #[serde(rename = "곳", default)] at: BTreeMap<String, i64> }
thread_local! {
    /// 앞 다섯 자리 → 이 문서가 따르는 판
    static FOLLOW: RefCell<BTreeMap<String, Fol>> = const { RefCell::new(BTreeMap::new()) };
    /// 되돌리기 · 다시 하기 때 견본도 함께 (칸 상태는 문서의 되돌리기에 있음)
    static BACK: RefCell<Vec<Rec>> = const { RefCell::new(Vec::new()) };
    static FWD: RefCell<Vec<Rec>> = const { RefCell::new(Vec::new()) };
    /// 문서를 열면서 이 PC의 「내 견본」이 문서의 것으로 바뀐 견본들 (한 번 알리고 비움)
    static NEWS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}
fn fkey(a: &App) -> String { format!("{}:따름", a.key) }
fn follow(code: &str) -> Option<Fol> { FOLLOW.with(|f| f.borrow().get(code).cloned()) }
fn tag(a: &App, k: &str) -> Option<String> { a.s.tag.get(k).filter(|t| !t.is_empty()).cloned() }
/// 견본의 판이 이 문서가 알던 것보다 올라갔으면(다른 문서 · 다른 창에서 고침): 여기 칸들은 알던 판에 남은 것으로 적음
fn norm(a: &App, it: &Value) -> Option<Fol> {
    let (code, r) = (sv(&it["코드"]), c::rev(it));
    let mut f = follow(&code)?;
    if f.rev == r { return Some(f); }
    if f.rev < r && !c::def_at(it, f.rev).iter().all(|d| c::same_def(d, it)) { for (k, _) in cells(a, &code) { if let Some(t) = tag(a, &k) { let v = f.rev; f.at.entry(t).or_insert(v); } } }
    f.rev = r; f.at.retain(|_, v| *v < r);
    set_follow(a, &code, Some(f.clone()));
    Some(f)
}
/// 이름표를 고쳤으면 기억한 칸도 새 이름으로
pub fn renamed(a: &App, old: &BTreeMap<String, String>) {
    let m: HashMap<&String, &String> = old.iter().filter_map(|(k, x)| a.s.tag.get(k).filter(|y| *y != x).map(|y| (x, y))).collect();
    if m.is_empty() { return; }
    let l: Vec<(String, Fol)> = FOLLOW.with(|f| f.borrow().iter().filter(|(_, f)| f.at.keys().any(|t| m.contains_key(t))).map(|(c, f)| (c.clone(), f.clone())).collect());
    for (code, mut f) in l { f.at = std::mem::take(&mut f.at).into_iter().map(|(t, r)| (m.get(&t).map(|x| x.to_string()).unwrap_or(t), r)).collect(); set_follow(a, &code, Some(f)); }
}
fn set_follow(a: &App, code: &str, v: Option<Fol>) {
    FOLLOW.with(|f| { let mut f = f.borrow_mut(); match v { Some(v) => { f.insert(code.into(), v); } None => { f.remove(code); } }
        if let Ok(Some(s)) = win().local_storage() { let _ = s.set_item(&fkey(a), &serde_json::to_string(&*f).unwrap_or_default()); } });
}

// ───────────────────────── 견본 찾기 · 코드 매기기 ─────────────────────────
fn list(a: &App) -> &Vec<Value> { static NO: Vec<Value> = Vec::new(); a.lib["칸"].as_array().unwrap_or(&NO) }
fn at_code(a: &App, code: &str) -> Option<usize> { list(a).iter().position(|x| x["코드"] == code) }
fn at_uid(a: &App, uid: &str) -> Option<usize> { list(a).iter().position(|x| x["id"] == uid) }
fn code_of(a: &App, k: &str) -> Option<(String, String)> { c::of(a.s.sty.get(k)).map(|(x, y)| (x.to_string(), y.to_string())) }
fn used(a: &App) -> HashSet<String> { list(a).iter().filter_map(|x| x["코드"].as_str().map(|s| s.to_string())).chain(a.s.sty.values().filter_map(|s| c::of(Some(s)).map(|x| x.0.to_string()))).collect() }
/// 코드가 없던 예전 견본에 코드 · 조각 번호를 매김 (이미 있으면 그대로)
fn ensure(a: &mut App, i: usize) {
    let mut it = a.lib["칸"][i].clone();
    if c::ready(&it) { return; }
    if it["코드"].as_str().map(|s| s.len() != 5).unwrap_or(true) { it["코드"] = json!(c::from_id(&sv(&it["id"]), &used(a))); }
    c::number(&mut it, &[]);
    if it["판"].is_null() { it["판"] = json!(1); }
    a.lib["칸"][i] = it; // 이 PC에 적는 일은 부른 쪽에서 (적으면서 목록의 차례가 바뀔 수 있음)
}
/// 붙일 때 적을 코드들 (조각 차례대로)
pub fn codes(a: &mut App, uid: &str) -> Vec<String> {
    let Some(i) = at_uid(a, uid) else { return vec![] };
    ensure(a, i);
    let it = a.lib["칸"][i].clone();
    let (code, rev) = (sv(&it["코드"]), c::rev(&it));
    let v = c::pieces(&it).iter().map(|p| format!("{}{}", code, p)).collect();
    // 지운 칸의 이름표를 새 칸이 이어 쓸 수 있으므로 지금 있는 칸만 남김
    let mut f = norm(a, &it).unwrap_or(Fol { rev, ..Default::default() });
    let live: HashSet<String> = cells(a, &code).iter().filter_map(|(k, _)| tag(a, k)).collect();
    f.at.retain(|t, _| live.contains(t));
    set_follow(a, &code, Some(f));
    kan::save_lib(a);
    v
}
/// 칸 자리를 등록하거나 레이아웃에 담을 때 코드는 빼고
pub fn strip(st: &mut Value) { if let Some(o) = st.as_object_mut() { o.remove(c::KEY); } }

// ───────────────────────── 여닫기 ─────────────────────────
/// 화면을 켤 때: 이 문서가 따르는 판 (보관해 둔 것 → 문서에 적힌 것)
pub fn init(a: &mut App) {
    BACK.with(|b| b.borrow_mut().clear()); FWD.with(|b| b.borrow_mut().clear());
    let doc = a.plan["내견본"].clone();
    FOLLOW.with(|f| f.borrow_mut().clear());
    merge(a, &doc);
    if let Some(m) = win().local_storage().ok().flatten().and_then(|s| s.get_item(&fkey(a)).ok().flatten()).and_then(|t| serde_json::from_str::<BTreeMap<String, Value>>(&t).ok()) { FOLLOW.with(|f| f.borrow_mut().extend(m.into_iter().filter_map(|(k, v)| Some((k, serde_json::from_value(v).ok()?))))); }
}
/// 저장한 문서를 열 때: 문서에 든 견본과 이 PC의 견본을 맞춤
pub fn opened(a: &mut App, plan: &Value) {
    BACK.with(|b| b.borrow_mut().clear()); FWD.with(|b| b.borrow_mut().clear());
    FOLLOW.with(|f| f.borrow_mut().clear());
    merge(a, &plan["내견본"].clone());
    let m = FOLLOW.with(|f| f.borrow().clone());
    if let Ok(Some(s)) = win().local_storage() { let _ = s.set_item(&fkey(a), &serde_json::to_string(&m).unwrap_or_default()); }
}
fn merge(a: &mut App, doc: &Value) {
    let mut ch = false;
    for d in doc["칸"].as_array().into_iter().flatten().filter(|d| c::ready(d)) {
        let Some(i) = at_uid(a, &sv(&d["id"])) else { continue };
        let was = a.lib["칸"][i].clone();
        ensure(a, i);
        ch |= was != a.lib["칸"][i];
        let mut m = a.lib["칸"][i].clone();
        if let Some(r) = c::absorb(&mut m, d) { FOLLOW.with(|f| f.borrow_mut().insert(sv(&m["코드"]), Fol { rev: r, at: serde_json::from_value(d["따름"].clone()).unwrap_or_default() })); if m != a.lib["칸"][i] { if !c::same_def(&m, &a.lib["칸"][i]) { NEWS.with(|n| n.borrow_mut().push(sv(&m["name"]))); } a.lib["칸"][i] = m; ch = true; } }
    }
    if ch { kan::save_lib(a); }
}
/// 방금 연 문서 때문에 이 PC의 견본이 바뀌었으면 알릴 글 (없으면 빈 글)
pub fn news() -> String { let v = NEWS.with(|n| std::mem::take(&mut *n.borrow_mut())); if v.is_empty() { String::new() } else { w::cp_news(&v[0], v.len()) } }
/// 문서에 적을 견본들: 앞 견본에 남은 칸이 있으면 그 이름표와 판도
pub fn lib_out(a: &App) -> Value {
    let mut l = a.lib.clone();
    for it in l["칸"].as_array_mut().into_iter().flatten() {
        let Some(mut f) = norm(a, it).filter(|f| !f.at.is_empty()) else { continue };
        let live: HashSet<String> = cells(a, &sv(&it["코드"])).iter().filter_map(|(k, _)| tag(a, k)).collect();
        f.at.retain(|t, _| live.contains(t));
        if !f.at.is_empty() { it["따름"] = json!(f.at); }
    }
    l
}

/// 이 문서의 칸이 따르는 견본만 (패키지 만들기)
pub fn used_items(a: &App) -> Vec<Value> { list(a).iter().filter(|x| x["코드"].as_str().map(|c| cells(a, c).iter().any(|(k, _)| a.live(k))).unwrap_or(false)).cloned().collect() }

// ───────────────────────── 쓴 곳 ─────────────────────────
/// 이 견본의 코드가 있는 칸들 (칸, 조각)
fn cells(a: &App, code: &str) -> Vec<(String, String)> {
    a.s.sty.iter().filter_map(|(k, s)| { let (x, y) = c::of(Some(s))?; if x == code && a.live(k) && a.s.geo.contains_key(k) { Some((k.clone(), y.to_string())) } else { None } }).collect()
}
/// 견본 안 조각의 자리(mm): 견본의 왼쪽 위에서
fn rel(a: &App, d: &Value, i: usize) -> [f64; 4] {
    if let Some(m) = pas_core::doc::mm_of(&d["속"]["mm"][i]) { return m; }
    let s = |j: usize| d["slots"][i][j].as_i64().unwrap_or(0);
    [a.g.x(s(1)) - a.g.x(0), a.g.y(s(3)) - a.g.y(0), a.g.ww(s(2)), a.g.hh(s(4))]
}
fn idx(d: &Value, piece: &str) -> Option<usize> { d["조각"].as_array()?.iter().position(|x| x == piece) }
struct Place { page: usize, cells: Vec<(String, String)> }
fn places(a: &App, it: &Value) -> Vec<Place> {
    let ds = c::defs(it, None);
    let v: Vec<c::Cell> = cells(a, &sv(&it["코드"])).into_iter().map(|(k, piece)| {
        let r = v269::rect(a, &k);
        let at = ds.iter().find_map(|d| idx(d, &piece).map(|i| rel(a, d, i))).unwrap_or([0.0; 4]);
        c::Cell { page: a.page_of(&k), gp: grp::name_of(a, &k), org: [r[0] - at[0], r[1] - at[1]], key: k, piece }
    }).collect();
    c::places(&v).into_iter().map(|g| Place { page: v[g[0]].page, cells: g.iter().map(|i| (v[*i].key.clone(), v[*i].piece.clone())).collect() }).collect()
}
fn label(a: &App, k: &str) -> String { a.s.lab.get(k).cloned().unwrap_or_else(|| if is_orig(k) { sv(&a.ob(k)["label"]) } else { a.s.add.get(k).map(|x| x.label.clone()).unwrap_or_default() }) }
fn close_to(p: f64, q: f64) -> bool { (p - q).abs() < 0.06 }
fn fit(d: &Value, w: f64, h: f64) -> Value { pas_core::shapefit::refit(d, w, h).unwrap_or_else(|| d.clone()) }
fn look(v: &Value) -> Value { let mut v = if v.is_object() { v.clone() } else { json!({}) }; if let Some(o) = v.as_object_mut() { for x in c::OWN { o.remove(x); } o.retain(|_, x| !x.is_null()); } v }
fn dat_now(a: &App, k: &str) -> Value { a.s.dat.get(k).map(pool::full).unwrap_or(Value::Null) }

/// 칸 하나에 옮길 것
#[derive(Default)]
struct Chg { k: String, lab: Option<String>, txt: Option<(String, Value)>, sty: Option<Value>, dat: Option<Value>, kind: Option<String>, rect: Option<[f64; 4]> }
enum Op { Set(Chg), Add { page: usize, i: usize, org: [f64; 2], mate: String }, Del(String), Off(String) }
#[derive(Default)]
struct Plan { ops: Vec<Op>, places: usize, pages: HashSet<usize>, kept: usize, gone: usize, locked: usize, done: Vec<String>, old: Vec<(String, i64)> }

/// 견본의 앞 정의 b(bi번째) → 새 정의 n(ni번째)의 바뀜을 칸 k에. shift = 견본의 왼쪽 위가 옮겨진 만큼
fn change(a: &App, k: &str, org: [f64; 2], shift: [f64; 2], b: &Value, bi: usize, n: &Value, ni: usize) -> (Chg, usize) {
    let (mut g, mut st) = (Chg { k: k.into(), ..Default::default() }, c::Stat::default());
    let (br, nr, cr) = (rel(a, b, bi), rel(a, n, ni), v269::rect(a, k));
    // 자리 · 크기 (칸에서 옮겼거나 크기를 바꾼 것은 그대로)
    let mut r = cr;
    let to = [nr[0] - shift[0], nr[1] - shift[1]];
    if !close_to(to[0], br[0]) || !close_to(to[1], br[1]) {
        if close_to(cr[0] - org[0], br[0]) && close_to(cr[1] - org[1], br[1]) { r[0] = org[0] + to[0]; r[1] = org[1] + to[1]; } else if !(close_to(cr[0] - org[0], to[0]) && close_to(cr[1] - org[1], to[1])) { st.kept += 1; }
    }
    for i in [2, 3] { if !close_to(br[i], nr[i]) { if close_to(cr[i], br[i]) { r[i] = nr[i]; } else if !close_to(cr[i], nr[i]) { st.kept += 1; } } }
    if (0..4).any(|i| !close_to(r[i], cr[i])) { g.rect = Some(r); }
    // 이름
    if let (Some(x), Some(y)) = (b["속"]["lab"][bi].as_str(), n["속"]["lab"][ni].as_str()) { if !c::same_text(x, y) { let now = label(a, k); if c::same_text(&now, x) { g.lab = Some(y.into()); } else if now != y { st.kept += 1; } } }
    // 글 (글 없이 등록한 견본은 뜻이 없음)
    if let Some(y) = n["속"]["txt"][ni].as_str() {
        let x = b["속"]["txt"][bi].as_str().unwrap_or("");
        let (xr, yr) = (&b["속"]["rt"][bi], &n["속"]["rt"][ni]);
        if !c::same_text(x, y) || !c::same(xr, yr) {
            let (now, rt) = (kan::text_of(a, k), a.s.rt.get(k).cloned().unwrap_or(Value::Null));
            if c::same_text(&now, x) && c::same(&rt, xr) { g.txt = Some((y.into(), yr.clone())); } else if now != y || !c::same(&rt, yr) { st.kept += 1; }
        }
    }
    // 꾸밈
    let now = look(a.s.sty.get(k).unwrap_or(&Value::Null));
    let v = c::merge3(&look(&b["sty"][bi]), &look(&n["sty"][ni]), &now, &mut st);
    if v != now { if c::sealed(&v) { st.kept += 1; } else { g.sty = Some(v); } }
    // 자료 (표 · 도형 · 칸 안 조각). 직접 그린 도형은 칸 크기를 따라 좌표가 바뀌므로 크기를 맞춰 견줌
    let (bd, nd) = (&b["dat"][bi], &n["dat"][ni]);
    let nd = if c::textless(n) { c::mute(bd, nd) } else { nd.clone() };
    if !c::same(bd, &nd) {
        let now = dat_now(a, k);
        let v = c::merge3(&fit(bd, cr[2], cr[3]), &fit(&nd, cr[2], cr[3]), &fit(&now, cr[2], cr[3]), &mut st);
        if !c::same(&v, &now) { if c::sealed(&v) { st.kept += 1; } else { g.dat = Some(v); } }
    }
    let (bk, nk) = (sv(&b["slots"][bi][0]), sv(&n["slots"][ni][0]));
    if bk != nk { let now = a.kind_of(k); if now == bk && !is_orig(k) { g.kind = Some(nk); } else if now != nk { st.kept += 1; } }
    (g, st.kept)
}
impl Chg { fn any(&self) -> bool { self.lab.is_some() || self.txt.is_some() || self.sty.is_some() || self.dat.is_some() || self.kind.is_some() || self.rect.is_some() } }
/// 정의 d로 볼 때 견본의 왼쪽 위가 있는 자리 (조각 대부분이 가리키는 곳)
fn org_of(a: &App, cells: &[(String, String)], d: &Value) -> [f64; 2] {
    c::mode(&cells.iter().filter_map(|(k, x)| { let (r, q) = (v269::rect(a, k), rel(a, d, idx(d, x)?)); Some([r[0] - q[0], r[1] - q[1]]) }).collect::<Vec<_>>()).map(|m| m.0).unwrap_or([0.0; 2])
}
/// 이 칸들이 정의 d와 다른 정도 (어느 판을 붙인 것인지 고르려고)
fn far(a: &App, cells: &[(String, String)], d: &Value, org: Option<[f64; 2]>) -> usize {
    let o = org.unwrap_or_else(|| org_of(a, cells, d));
    cells.iter().map(|(k, piece)| {
        let Some(i) = idx(d, piece) else { return 4 };
        let (x, y) = (look(&d["sty"][i]), look(a.s.sty.get(k).unwrap_or(&Value::Null)));
        let (x, y) = (x.as_object().unwrap(), y.as_object().unwrap());
        let mut n = x.iter().filter(|(f, v)| !c::same(v, y.get(*f).unwrap_or(&Value::Null))).count() + y.keys().filter(|f| !x.contains_key(*f)).count();
        let (r, q) = (v269::rect(a, k), rel(a, d, i));
        n += [2, 3].iter().filter(|j| !close_to(r[**j], q[**j])).count() + (!close_to(r[0] - o[0], q[0]) || !close_to(r[1] - o[1], q[1])) as usize;
        if let Some(t) = d["속"]["txt"][i].as_str() { if !c::same_text(&kan::text_of(a, k), t) { n += 1; } }
        if let Some(t) = d["속"]["lab"][i].as_str() { if !c::same_text(&label(a, k), t) { n += 1; } }
        if !c::same(&fit(&d["dat"][i], r[2], r[3]), &fit(&dat_now(a, k), r[2], r[3])) { n += 1; }
        n
    }).sum()
}
/// 붙인 뒤로 아무도 손대지 않은 칸인가 (지워도 되는가). 하나라도 다르거나 견줄 수 없으면 아님
fn untouched(a: &App, k: &str, piece: &str, now: &Value, d: &Value, i: usize, org: [f64; 2]) -> bool {
    if a.img_of(k).is_some() || !kan::part_srcs(&dat_now(a, k)).is_empty() || far(a, &[(k.into(), piece.into())], d, Some(org)) != 0 { return false; }
    let null = Value::Null;
    if !c::same_text(&kan::text_of(a, k), d["속"]["txt"][i].as_str().unwrap_or("")) || !c::same(a.s.rt.get(k).unwrap_or(&null), &d["속"]["rt"][i]) { return false; }
    let lab = label(a, k);
    if !d["속"]["lab"][i].is_string() && lab != kn(&a.kind_of(k)) { return false; }
    if a.s.hd.contains_key(k) || a.s.stamp.iter().any(|s| s["칸"] == k) { return false; }
    let Some(t) = tag(a, k) else { return false };
    if a.s.ext.values().any(|v| { let v = v.to_string(); v.contains(&json!(k).to_string()) || v.contains(&json!(t).to_string()) }) { return false; }
    // 이름표는 칸 이름에서 저절로 지어진 것이어야 함 (견본에서 이름이 바뀐 적이 있으면 그 앞 이름도)
    let stem = t.rsplit_once(' ').filter(|x| x.1.parse::<u32>().is_ok()).map(|x| x.0).unwrap_or(&t);
    let auto = v269::auto_tag(a, k);
    [t.as_str(), stem].iter().any(|t| *t == auto || c::defs(now, None).iter().any(|d| idx(d, piece).and_then(|i| d["속"]["lab"][i].as_str()).map(|l| c::same_text(t, l)).unwrap_or(false)))
}
/// 견본 now(지금 라이브러리 것)를 쓴 곳을 새 정의 to로 바꾸는 셈. skip = 고친 바로 그 칸들
fn plan(a: &App, now: &Value, to: &Value, skip: &HashSet<String>) -> Plan {
    let mut out = Plan::default();
    let (cur, fol) = (c::rev(now), norm(a, now).unwrap_or_default());
    for p in places(a, now) {
        let tags: Vec<String> = p.cells.iter().filter_map(|(k, _)| tag(a, k)).collect();
        // 이 곳이 따르는 판: 칸마다 다르게 적혀 있으면 지금 판으로 봄 (다른 것은 모두 따로 고친 것으로 남음)
        let r = tags.first().and_then(|t| fol.at.get(t)).copied().filter(|r| tags.len() == p.cells.len() && tags.iter().all(|t| fol.at.get(t) == Some(r))).unwrap_or(cur);
        let bases = c::def_at(now, r);
        if p.cells.iter().any(|(k, _)| skip.contains(k)) { // 고친 칸이 든 곳: 견본에서 빠진 나머지 칸은 잇지 않음
            for (k, _) in &p.cells { if !skip.contains(k) { out.ops.push(Op::Off(k.clone())); } }
            out.done.extend(tags);
            continue;
        }
        let b = if bases.len() == 1 { &bases[0] } else { bases.iter().min_by_key(|d| far(a, &p.cells, d, None)).unwrap() };
        let both: Vec<(usize, usize)> = c::pieces(b).iter().enumerate().filter_map(|(i, x)| idx(to, x).map(|j| (i, j))).collect();
        let shift = c::mode(&both.iter().map(|(i, j)| { let (x, y) = (rel(a, b, *i), rel(a, to, *j)); [y[0] - x[0], y[1] - x[1]] }).collect::<Vec<_>>()).map(|m| m.0).unwrap_or([0.0; 2]);
        let org = org_of(a, &p.cells, b);
        let (mut ops, mut kept, mut gone, mut known) = (vec![], 0, 0, 0);
        for (k, x) in &p.cells {
            let Some(i) = idx(b, x) else { continue };
            known += 1;
            match idx(to, x) {
                Some(j) => { let (g, n) = change(a, k, org, shift, b, i, to, j); if n > 0 { kept += 1; } if g.any() { ops.push(Op::Set(g)); } }
                // 견본에서 뺀 조각: 붙인 그대로면 빼고, 손댄 칸이면 남기고 이음만 끊음
                None => { if untouched(a, k, x, now, b, i, org) { gone += 1; ops.push(Op::Del(k.clone())); } else { kept += 1; ops.push(Op::Off(k.clone())); } }
            }
        }
        // 견본에 더한 조각 (한 칸만 따로 복사해 둔 곳에는 넣지 않음)
        if known > 1 || (known == 1 && c::pieces(b).len() == 1) {
            for (j, x) in c::pieces(to).iter().enumerate() { if idx(b, x).is_none() { ops.push(Op::Add { page: p.page, i: j, org: [org[0] - shift[0], org[1] - shift[1]], mate: p.cells[0].0.clone() }); } }
        }
        if !ops.is_empty() && p.cells.iter().any(|(k, _)| hub::lock_of(&a.s, k, p.page) != "자유") { out.locked += 1; out.old.extend(tags.into_iter().map(|t| (t, r))); continue; }
        out.done.extend(tags); out.kept += kept;
        if ops.is_empty() { continue; }
        out.places += 1; out.pages.insert(p.page); out.gone += gone; out.ops.extend(ops);
    }
    out
}
fn set_rect(a: &mut App, k: &str, r: [f64; 4]) {
    let g = v269::snap(a, r);
    let q = [a.g.x(g[0]), a.g.y(g[2]), a.g.ww(g[1]), a.g.hh(g[3])];
    if !a.s.mm.contains_key(k) && (0..4).all(|i| close_to(q[i], r[i])) { a.s.geo.insert(k.into(), g); } else { multi::put_mm(a, k, r.map(|v| (v * 1000.0).round() / 1000.0)); }
}
fn put_text(a: &mut App, k: &str, t: &str, rt: &Value) { a.s.txt.insert(k.into(), t.into()); if rt.is_array() { a.s.rt.insert(k.into(), rt.clone()); } else { a.s.rt.remove(k); } }
fn put_look(a: &mut App, k: &str, v: Value) {
    let mut v = v;
    if let Some(o) = a.s.sty.get(k) { for f in c::OWN { if !o[f].is_null() { v[f] = o[f].clone(); } } }
    if v.as_object().map(|o| o.is_empty()).unwrap_or(true) { a.s.sty.remove(k); } else { a.s.sty.insert(k.into(), v); }
}
fn run(a: &mut App, code: &str, to: &Value, ops: Vec<Op>) {
    for o in ops {
        match o {
            Op::Off(k) => kan::sty_set(a, &k, c::KEY, Value::Null),
            Op::Del(k) => a.remove_block(&k),
            Op::Set(g) => {
                if let Some(t) = g.lab { a.s.lab.insert(g.k.clone(), t); }
                if let Some((t, rt)) = g.txt { put_text(a, &g.k, &t, &rt); }
                if let Some(v) = g.sty { put_look(a, &g.k, v); }
                if let Some(d) = g.dat { if d.is_null() { a.s.dat.remove(&g.k); } else { a.s.dat.insert(g.k.clone(), d); } }
                if let (Some(t), Some(x)) = (g.kind, a.s.add.get_mut(&g.k)) { x.kind = t; }
                if let Some(r) = g.rect { set_rect(a, &g.k, r); }
            }
            Op::Add { page, i, org, mate } => {
                let q = rel(a, to, i);
                let r = [org[0] + q[0], org[1] + q[1], q[2], q[3]];
                let kind = sv(&to["slots"][i][0]);
                let lab = to["속"]["lab"][i].as_str().map(|t| t.to_string()).unwrap_or_else(|| kn(&kind).to_string());
                let g = v269::snap(a, r);
                let k = a.new_block(page, &kind, &lab, g);
                set_rect(a, &k, r);
                if !to["dat"][i].is_null() { a.s.dat.insert(k.clone(), to["dat"][i].clone()); }
                if let Some(t) = to["속"]["txt"][i].as_str() { put_text(a, &k, t, &to["속"]["rt"][i]); }
                put_look(a, &k, look(&to["sty"][i]));
                kan::sty_set(a, &k, c::KEY, json!(format!("{}{}", code, c::pieces(to)[i])));
                if let Some(z) = a.s.sty.get(&mate).map(|s| s["z"].clone()).filter(|z| !z.is_null()) { kan::sty_set(a, &k, "z", z); }
                let gp = grp::name_of(a, &mate).unwrap_or_else(|| { let g = grp::fresh_name(a); grp::set_name(a, &mate, Some(&g)); g });
                grp::set_name(a, &k, Some(&gp));
            }
        }
    }
}

// ───────────────────────── 견본 고치기 (하나뿐인 길) ─────────────────────────
/// 견본을 새로 만들거나 고침. 쓴 곳이 있으면 물어본 뒤 함께 바꿈.
/// uid = 고치는 견본의 id (모르면 None: 고친 칸의 코드 → 같은 이름과 갈래로 찾음)
/// item = 새 정의 {name, cat, slots, dat, sty, 속, (조각)} — 조각을 주면 그 번호를 이어받고 null은 새 조각, 안 주면 종류와 자리로 짝지음
/// src = 이 정의를 뜬 페이지의 칸들(slots와 같은 차례, 없으면 빈 것) · group = 그 칸들을 한 그룹으로
/// after(있던 견본인가, 함께 바뀐 곳 수) = 끝난 뒤에 할 일. 취소하면 부르지 않음
/// 글이 앞 견본과 다르면 모양만 바꾸는 것이 기본이고, 물음에서 켤 때만 글도 바꿈 (v2.6.30)
pub fn save_item(a: &mut App, uid: Option<&str>, item: Value, src: Vec<String>, group: bool, after: impl FnOnce(&mut App, bool, usize) + 'static) {
    let j = ready(a, uid, &item, &src, false);
    let all = if j.talk.any() { Some(ready(a, uid, &item, &src, true)) } else { None };
    let spread = all.as_ref().map(|x| worded(a, &j, x)).unwrap_or(0);
    // 칸 등록은 글까지 담겠다고 이미 고른 것: 다른 곳의 글이 바뀔 때만 물음
    if let (Some(x), true) = (&all, uid.is_none() && spread == 0) { if x.plan.places == 0 { if let Some(x) = all { finish(a, x, src, group, after); } return; } }
    if j.plan.places == 0 && all.is_none() { finish(a, j, src, group, after); return; }
    let name = sv(&j.item["name"]);
    let ask = |p: &Plan| w::cp_ask(p.places, p.pages.len(), p.gone, p.kept, p.locked, false);
    let msg = ask(&j.plan) + if j.talk.drawn { w::CP_DRAWN } else { "" };
    let title = if j.plan.places == 0 && spread == 0 { w::cp_title_only(&name) } else { w::cp_title(&name) };
    let id = Some(sv(&j.item["id"]));
    let Some(x) = all else {
        ui::confirm(&title, &msg, w::CP_OK, false, move || { with(|a| { let j = ready(a, id.as_deref(), &item, &src, false); finish(a, j, src, group, after); }); });
        return;
    };
    let pick = ui::Pick { label: w::cp_pick(&j.talk.said, &j.talk.added, spread), note: w::cp_pick_note(&j.talk.said, &j.talk.added), off: msg + w::CP_KEPT, on: ask(&x.plan) };
    ui::confirm_pick(&title, pick, if j.plan.places == 0 && spread == 0 { w::CP_OK_ONLY } else { w::CP_OK }, move |on| { with(|a| {
        let j = ready(a, id.as_deref(), &item, &src, on);
        let same = j.at.map(|i| c::rev(&list(a)[i]) == c::rev(&j.item)).unwrap_or(false);
        finish(a, j, src, group, after);
        if !on { toast(&w::cp_kept_done(&name, same)); }
    }); });
}
/// 글까지 바꿀 때 글이 더 바뀌는 곳 수
fn worded(a: &App, off: &Job, on: &Job) -> usize {
    let Some(it) = on.at.map(|i| list(a)[i].clone()) else { return 0 };
    let map = |j: &Job| -> BTreeMap<String, String> { j.plan.ops.iter().filter_map(|o| match o { Op::Set(g) if g.txt.is_some() || g.dat.is_some() => Some((g.k.clone(), format!("{:?}{:?}", g.txt, g.dat))), _ => None }).collect() };
    let (x, y) = (map(off), map(on));
    let words = |i: usize| on.item["속"]["txt"][i] != off.item["속"]["txt"][i] || on.item["dat"][i] != off.item["dat"][i];
    let new: HashSet<&String> = on.plan.ops.iter().filter_map(|o| match o { Op::Add { i, mate, .. } if words(*i) => Some(mate), _ => None }).collect();
    places(a, &it).iter().filter(|p| p.cells.iter().any(|(k, _)| x.get(k) != y.get(k) || new.contains(k))).count()
}
/// talk = 글이 앞 견본과 다른 것
struct Job { at: Option<usize>, item: Value, plan: Plan, link: bool, talk: c::Talk }
/// words = 글도 바꿈 (아니면 견본의 글은 앞의 것 그대로)
fn ready(a: &mut App, uid: Option<&str>, item: &Value, src: &[String], words: bool) -> Job {
    let name = sv(&item["name"]);
    let from = src.first().and_then(|k| code_of(a, k)).map(|x| x.0).filter(|x| src.iter().all(|k| code_of(a, k).map(|y| y.0 == *x).unwrap_or(false))).and_then(|x| at_code(a, &x));
    let at = match uid { Some(u) => at_uid(a, u), None => from.filter(|i| sv(&list(a)[*i]["name"]) == name).or_else(|| list(a).iter().position(|x| sv(&x["name"]) == name && x["cat"] == item["cat"])) };
    let mut it = item.clone();
    let given: Option<Vec<Option<String>>> = item["조각"].as_array().map(|v| v.iter().map(|x| x.as_str().map(|s| s.to_string())).collect());
    let Some(i) = at else {
        if it["id"].as_str().map(|s| s.is_empty()).unwrap_or(true) { it["id"] = json!(uid.map(|s| s.to_string()).unwrap_or_else(|| format!("u{}{}", (now_ms() as u64) % 1_000_000_000, rand36()))); }
        it["코드"] = json!(c::fresh(&used(a), js_sys::Math::random));
        it["판"] = json!(1);
        c::number(&mut it, &[]);
        // 다른 견본에서 온 칸을 새 이름으로 등록: 그 견본을 붙인 것 전부를 골랐을 때만 새 견본으로 옮김 (일부만이면 이어짐을 그대로 둠)
        let link = match from { Some(f) => { let ps = places(a, &list(a)[f]); let s: HashSet<&String> = src.iter().collect(); ps.iter().filter(|p| p.cells.iter().any(|(k, _)| s.contains(k))).all(|p| p.cells.iter().all(|(k, _)| s.contains(k))) } None => true };
        return Job { at, item: it, plan: Plan::default(), link, talk: c::Talk::default() };
    };
    ensure(a, i);
    let old = list(a)[i].clone();
    for f in ["id", "코드", "다음"] { it[f] = old[f].clone(); }
    let code = sv(&old["코드"]);
    let own: Vec<Option<String>> = src.iter().map(|k| code_of(a, k).filter(|x| x.0 == code).map(|x| x.1)).collect();
    c::number(&mut it, &given.unwrap_or_else(|| if own.iter().any(|x| x.is_some()) { own } else { c::hints(&old, item) }));
    // 「이 모양으로」에서 글 없이 뜬 자료(표 · 일정)는 견본의 내용을 비우지 않음
    if uid.is_some() && c::textless(&it) { for (j, p) in c::pieces(&it).iter().enumerate() { if let Some(i) = idx(&old, p) { it["dat"][j] = c::mute(&old["dat"][i], &it["dat"][j]); } } }
    // 꾸밈이 없는 칸({})은 없음(null)과 같음: 바뀐 것 없이 판만 오르지 않게
    for j in 0..c::pieces(&it).len() { if it["sty"][j].as_object().is_some_and(|o| o.values().all(|v| v.is_null())) { it["sty"][j] = Value::Null; } }
    let mut quiet = it.clone();
    let talk = c::keep_text(&old, &mut quiet);
    if !words { it = quiet; }
    c::revise(&old, &mut it);
    let plan = plan(a, &old, &it, &src.iter().cloned().collect());
    Job { at, item: it, plan, link: true, talk }
}
fn finish(a: &mut App, j: Job, src: Vec<String>, group: bool, after: impl FnOnce(&mut App, bool, usize)) {
    let Job { at, item, plan, link, .. } = j;
    let code = sv(&item["코드"]);
    let free = |a: &App, k: &String| hub::lock_of(&a.s, k, a.page_of(k)) == "자유";
    let tie: Vec<(String, String)> = if link { src.iter().zip(c::pieces(&item)).filter(|(k, _)| free(a, k)).map(|(k, p)| (k.clone(), format!("{}{}", code, p))).filter(|(k, v)| a.s.sty.get(k).map(|s| s[c::KEY] != v.as_str()).unwrap_or(true)).collect() } else { vec![] };
    let group = group && src.len() > 1 && src.iter().all(|k| free(a, k));
    let uid = sv(&item["id"]);
    let mut before = (at.map(|i| list(a)[i].clone()).unwrap_or(Value::Null), follow(&code));
    let touch = !tie.is_empty() || group || !plan.ops.is_empty();
    if touch { a.snap(); }
    match at { Some(i) => a.lib["칸"][i] = item.clone(), None => { if let Some(v) = a.lib["칸"].as_array_mut() { v.push(item.clone()); } } }
    for (k, v) in tie { kan::sty_set(a, &k, c::KEY, json!(v)); }
    if group { let g = grp::fresh_name(a); for k in &src { grp::set_name(a, k, Some(&g)); } }
    let n = plan.places;
    run(a, &code, &item, plan.ops);
    // 그 사이 다른 창이 같은 견본을 고쳤으면: 이것이 남고, 되돌리면 그 창의 것으로
    if let Some(x) = kan::refresh_lib(a).into_iter().find(|x| x["id"] == uid.as_str()) { if at.is_some() { before.0 = x; } }
    let r = at_uid(a, &uid).map(|i| c::rev(&list(a)[i])).unwrap_or(1);
    set_follow(a, &code, Some(moved(before.1.clone(), r, plan.done, plan.old)));
    if touch {
        if !before.0.is_null() { remember(a, &code, before.0, before.1); }
        a.commit();
    }
    after(a, at.is_some(), n);
    kan::draw_prop(a);
}
/// 맞춘 칸은 지금 판으로, 잠겨 건너뛴 칸만 따르던 판을 기억
fn moved(f: Option<Fol>, r: i64, done: Vec<String>, old: Vec<(String, i64)>) -> Fol {
    let mut f = f.unwrap_or_default();
    for t in done { f.at.remove(&t); }
    f.at.extend(old); f.rev = r; f.at.retain(|_, v| *v < r);
    f
}
fn remember(a: &App, code: &str, item: Value, f: Option<Fol>) {
    let Some(t) = a.undo.last() else { return };
    let i = a.undo.len() - 1;
    let now = at_code(a, code).map(|i| list(a)[i].clone()).unwrap_or(Value::Null);
    FWD.with(|v| v.borrow_mut().clear());
    BACK.with(|v| { let mut v = v.borrow_mut(); v.retain(|r| r.idx < i); v.push(Rec { idx: i, h0: safe::hash(t), h1: String::new(), code: code.into(), uid: sv(&item["id"]), item: [item, now], follow: [f, follow(code)] }); });
}
/// 되돌리기 목록의 맨 앞을 버렸을 때
pub fn on_trim() { BACK.with(|v| { let mut v = v.borrow_mut(); v.retain(|r| r.idx > 0); for r in v.iter_mut() { r.idx -= 1; } }); }
/// 되돌리기: t = 꺼낸 상태(목록의 i번째였음), cur = 되돌리기 바로 앞 상태
pub fn on_undo(a: &mut App, t: &str, i: usize, cur: &str) {
    let r = BACK.with(|v| { let mut v = v.borrow_mut(); v.retain(|r| r.idx <= i); if v.last().map(|r| r.idx == i && r.h0 == safe::hash(t)).unwrap_or(false) { v.pop() } else { None } });
    if let Some(mut r) = r { r.h1 = safe::hash(cur); restore(a, &r, 1, 0); FWD.with(|v| v.borrow_mut().push(r)); }
}
/// 다시 하기: t = 꺼낸 상태, i = 지금 상태가 되돌리기 목록에 들어갈 자리
pub fn on_redo(a: &mut App, t: &str, i: usize) {
    let r = FWD.with(|v| { let mut v = v.borrow_mut(); if v.last().map(|r| r.idx == i && r.h1 == safe::hash(t)).unwrap_or(false) { v.pop() } else { None } });
    if let Some(r) = r { restore(a, &r, 0, 1); BACK.with(|v| v.borrow_mut().push(r)); }
}
fn restore(a: &mut App, r: &Rec, from: usize, to: usize) {
    set_follow(a, &r.code, r.follow[to].clone());
    // 그 사이 견본을 또 고쳤거나 지웠으면 견본은 그대로 둠
    if let Some(i) = at_uid(a, &r.uid) { if list(a)[i] == r.item[from] && r.item[0] != r.item[1] { a.lib["칸"][i] = r.item[to].clone(); let _ = kan::refresh_lib(a); } }
}

// ───────────────────────── 떼어 내기 · 이 모양으로 · 맞추기 ─────────────────────────
fn linked(a: &App) -> Vec<String> { multi::targets(a).into_iter().filter(|k| code_of(a, k).map(|x| at_code(a, &x.0).is_some()).unwrap_or(false)).collect() }
pub fn has(a: &App) -> bool { !linked(a).is_empty() }
pub fn unlink() {
    with(|a| {
        let ks = linked(a);
        if ks.is_empty() { toast(w::CP_NONE); return; }
        if let Some(l) = ks.iter().map(|k| hub::lock_of(&a.s, k, a.page_of(k))).find(|l| matches!(*l, "잠김" | "글만")) { toast(w::lock_move_toast(l)); return; }
        a.snap();
        for k in &ks { kan::sty_set(a, k, c::KEY, Value::Null); }
        a.commit(); kan::draw_prop(a);
        toast(&w::cp_off(ks.len()));
    });
}
/// 고른 칸이 든 곳의 지금 모양을 견본에
pub fn from_here() {
    with(|a| {
        let Some((k, i)) = a.sel.clone().and_then(|k| { let x = code_of(a, &k)?; Some((k, at_code(a, &x.0)?)) }) else { toast(w::CP_NONE); return };
        let it = list(a)[i].clone();
        let Some(p) = places(a, &it).into_iter().find(|p| p.cells.iter().any(|x| x.0 == k)) else { return };
        let ord = c::pieces(&it);
        let mut ks = p.cells; ks.sort_by_key(|x| ord.iter().position(|y| *y == x.1).unwrap_or(usize::MAX));
        // 그룹에 새로 넣은 칸도 견본의 조각으로
        let mut ks: Vec<String> = ks.into_iter().map(|x| x.0).collect();
        for m in grp::members(a, &k) { if !ks.contains(&m) && code_of(a, &m).is_none() { ks.push(m); } }
        let item = if it["속"].is_object() { kan::make_item(a, &sv(&it["name"]), &ks, c::wordy(&it)) } else { kan::make_plain(a, &sv(&it["name"]), &ks) };
        let (uid, name) = (sv(&it["id"]), sv(&it["name"]));
        save_item(a, Some(&uid), item, ks, false, move |_, _, n| toast(&w::cp_done(&name, n)));
    });
}
/// 앞 견본 모양으로 남은 곳들을 지금 견본에
pub fn catch_up() {
    with(|a| {
        let Some(i) = a.sel.clone().and_then(|k| code_of(a, &k)).and_then(|x| at_code(a, &x.0)) else { return };
        let it = list(a)[i].clone();
        let p = plan(a, &it, &it, &HashSet::new());
        // 지울 칸이 있으면 몇 개인지 먼저 물음
        if p.gone == 0 { caught(a, it, p); return; }
        let (msg, uid) = (w::cp_ask(p.places, p.pages.len(), p.gone, p.kept, p.locked, true), sv(&it["id"]));
        ui::confirm(&w::cp_now_title(&sv(&it["name"])), &msg, w::CP_NOW_OK, false, move || { with(|a| { let Some(i) = at_uid(a, &uid) else { return }; let it = list(a)[i].clone(); let p = plan(a, &it, &it, &HashSet::new()); caught(a, it, p); }); });
    });
}
fn caught(a: &mut App, it: Value, p: Plan) {
    let (code, name, n, locked) = (sv(&it["코드"]), sv(&it["name"]), p.places, p.locked);
    let f = follow(&code);
    if n > 0 { a.snap(); run(a, &code, &it, p.ops); }
    set_follow(a, &code, Some(moved(f.clone(), c::rev(&it), p.done, p.old)));
    if n > 0 { remember(a, &code, it, f); a.commit(); }
    kan::draw_prop(a);
    toast(&w::cp_caught(&name, n, locked));
}
/// 오른쪽 패널의 한 자리
pub fn panel_html(a: &App, k: &str) -> String {
    let Some((code, piece)) = code_of(a, k) else { return String::new() };
    let Some(i) = at_code(a, &code) else { return String::new() };
    let it = &list(a)[i];
    let ps = places(a, it);
    let pages: HashSet<usize> = ps.iter().map(|p| p.page).collect();
    let g = a.s.geo.get(k).copied().unwrap_or([0, 1, 0, 1]);
    let old = if norm(a, it).map(|f| !f.at.is_empty()).unwrap_or(false) { let p = plan(a, it, it, &HashSet::new()); p.places + p.locked } else { 0 };
    format!(r#"<div class="cpl"><div class="cpi" id="cpInfo" title="{}">{}</div><div class="pg2"><button class="sdbtn" data-act="cpoff" title="{}">{}</button><button class="sdbtn" data-act="cphere" title="{}">{}</button></div>{}</div>"#,
        w::CP_CODE_TIP, w::cp_info(&esc(&sv(&it["name"])), ps.len(), pages.len(), &format!("{}{}", code, piece), g[2] + 1, g[0] + 1), w::CP_OFF_TIP, w::cp_off_btn(linked(a).len()), w::CP_HERE_TIP, w::CP_HERE,
        if old > 0 { format!(r#"<div class="pg2"><button class="sdbtn" data-act="cpnow" title="{}">{}</button></div>"#, w::CP_NOW_TIP, w::cp_now(old)) } else { String::new() })
}
