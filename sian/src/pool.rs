//! v2.6.14 큰 도형(SVG) 모아 두기 — 되돌리기 · 자동 보관에 같은 그림을 몇 벌씩 담지 않게, 칸 자료에는 「@지문」만 두고 알맹이는 여기 한 벌
//! 저장 · 내보내기 · 명령으로 나갈 때(expand)는 늘 알맹이로 되돌려 넣음 (문서 모양은 그대로)
use super::*;

thread_local! {
    static POOL: RefCell<HashMap<String, Rc<String>>> = RefCell::new(HashMap::new());
    /// 배치표에 처음부터 있던 것 (다시 켜도 배치표에서 나오므로 따로 보관하지 않음)
    static BASE: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static WARN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static LAST: RefCell<String> = const { RefCell::new(String::new()) };
}
const MIN: usize = 1200;
fn hash(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
    format!("@{:016x}{:x}", h, s.len())
}
fn is_ref(s: &str) -> bool { s.starts_with('@') && s.len() < 40 }
pub fn pack(d: &mut Value) {
    if !v2614::is_shape(d) { return; }
    let Some(s) = d["svg"].as_str() else { return };
    if is_ref(s) || s.len() < MIN { return; }
    let h = hash(s);
    POOL.with(|p| { p.borrow_mut().entry(h.clone()).or_insert_with(|| Rc::new(s.to_string())); });
    d["svg"] = json!(h);
}
pub fn pack_all(m: &mut BTreeMap<String, Value>) { for d in m.values_mut() { pack(d); } }
pub fn mark_base() { BASE.with(|b| *b.borrow_mut() = POOL.with(|p| p.borrow().keys().cloned().collect())); }
/// 도형 자료의 알맹이
pub fn svg(d: &Value) -> Rc<String> {
    let s = d["svg"].as_str().unwrap_or("");
    if is_ref(s) { POOL.with(|p| p.borrow().get(s).cloned()).unwrap_or_default() } else { Rc::new(s.to_string()) }
}
pub fn full(d: &Value) -> Value { let mut d = d.clone(); if v2614::is_shape(&d) { let s = svg(&d); d["svg"] = json!(*s); } d }
/// 편집 상태(St를 JSON으로) → 알맹이를 넣은 것
pub fn expand(mut st: Value) -> Value {
    if let Some(o) = st["dat"].as_object_mut() { for d in o.values_mut() { if v2614::is_shape(d) { *d = full(d); } } }
    st
}
/// 자동 보관(브라우저) — 배치표에 없던 도형만 따로 한 벌
pub fn store(key: &str, dat: &BTreeMap<String, Value>) {
    let Ok(Some(ls)) = win().local_storage() else { return };
    let mut o = Map::new();
    for d in dat.values() { if let Some(s) = d["svg"].as_str().filter(|s| is_ref(s)) { if !BASE.with(|b| b.borrow().contains(s)) { o.insert(s.into(), json!(*svg(d))); } } }
    let sig = o.keys().cloned().collect::<Vec<_>>().join(",");
    if LAST.with(|l| *l.borrow() == sig) { return; }
    let k = format!("{}:도형", key);
    let ok = if o.is_empty() { ls.remove_item(&k).is_ok() } else { ls.set_item(&k, &Value::Object(o).to_string()).is_ok() };
    if ok { LAST.with(|l| *l.borrow_mut() = sig); } else { full_warn(); }
}
pub fn load(key: &str) {
    let Some(t) = win().local_storage().ok().flatten().and_then(|l| l.get_item(&format!("{}:도형", key)).ok().flatten()) else { return };
    if let Ok(Value::Object(o)) = serde_json::from_str::<Value>(&t) { POOL.with(|p| { for (k, v) in o { if let Some(s) = v.as_str() { p.borrow_mut().insert(k, Rc::new(s.into())); } } }); }
}
/// 알맹이를 잃은 참조는 처음 배치표 것으로 (빈 칸으로 남지 않게)
pub fn heal(st: &mut St, orig: &BTreeMap<String, Value>) {
    for (k, d) in st.dat.iter_mut() { if d["svg"].as_str().map(|s| is_ref(s) && POOL.with(|p| !p.borrow().contains_key(s))).unwrap_or(false) { if let Some(o) = orig.get(k) { *d = o.clone(); } } }
}
/// 브라우저 보관 자리가 꽉 참 — 한 번만 알림
pub fn full_warn() { if !WARN.with(|w| w.replace(true)) { toast(words::QUOTA_FULL); } }
