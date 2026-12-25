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
/// 배치표에 있던 도형들. 본체가 켠 화면이면 이름만 와 있고 알맹이는 get 이 받아 옴
pub fn mark_base(m: &BTreeMap<String, Value>) { BASE.with(|b| *b.borrow_mut() = m.values().filter_map(|d| d["svg"].as_str()).filter(|s| is_ref(s)).map(String::from).collect()); }
fn known(s: &str) -> bool { POOL.with(|p| p.borrow().contains_key(s)) || BASE.with(|b| b.borrow().contains(s)) }
/// 받아 온 알맹이를 이만큼까지만 들고 있음 (넘으면 비우고 필요할 때 다시 받음)
const HOLD: usize = 48_000_000;
thread_local! { static GOT: RefCell<(usize, Vec<String>)> = const { RefCell::new((0, Vec::new())) }; }
fn get(s: &str) -> Option<Rc<String>> {
    if let Some(x) = POOL.with(|p| p.borrow().get(s).cloned()) { return Some(x); }
    let t = Rc::new(fetch(s)?);
    GOT.with(|g| {
        let mut g = g.borrow_mut();
        if g.0 + t.len() > HOLD { let l = std::mem::take(&mut g.1); g.0 = 0; POOL.with(|p| { let mut p = p.borrow_mut(); for k in l { p.remove(&k); } }); }
        g.0 += t.len(); g.1.push(s.to_string());
        POOL.with(|p| p.borrow_mut().insert(s.to_string(), t.clone()));
    });
    Some(t)
}
/// 알맹이를 바로 받음: 브라우저에 받아 둔 것 → 본체. 받은 것이 이름과 맞는지 확인
fn fetch(s: &str) -> Option<String> {
    let ask = |url: &str, tok: bool| -> Option<String> {
        let x = web_sys::XmlHttpRequest::new().ok()?;
        x.open_with_async("GET", url, false).ok()?;
        if tok { x.set_request_header("X-PAS-Token", &Reflect::get(&win(), &"__pasToken".into()).ok()?.as_string()?).ok()?; }
        x.send().ok()?;
        if x.status().ok()? != 200 { return None; }
        x.response_text().ok().flatten().filter(|t| hash(t) == s)
    };
    let b = Reflect::get(&win(), &"__pasBridge".into()).ok()?;
    let u = Reflect::get(&b, &"blobUrl".into()).ok().and_then(|f| f.dyn_into::<js_sys::Function>().ok()).and_then(|f| f.call1(&b, &s.into()).ok()).and_then(|u| u.as_string()).filter(|u| !u.is_empty());
    if let Some(u) = u { let r = ask(&u, false); let _ = web_sys::Url::revoke_object_url(&u); if r.is_some() { return r; } }
    ask(&format!("/api/blob?h={}", js_sys::encode_uri_component(s)), true)
}
/// 배치표 지문을 본체에 물어봄 (알맹이를 본체가 들고 있음)
pub fn ask_sig(plan: &Value) -> Option<String> {
    if !lite() { return None; }
    let x = web_sys::XmlHttpRequest::new().ok()?;
    x.open_with_async("POST", "/api/base-sig", false).ok()?;
    x.set_request_header("X-PAS-Token", &Reflect::get(&win(), &"__pasToken".into()).ok()?.as_string()?).ok()?;
    x.send_with_opt_str(Some(&json!({"쪽": plan["쪽"]}).to_string())).ok()?;
    if x.status().ok()? != 200 { return None; }
    x.response_text().ok().flatten().filter(|t| t.len() == 16)
}
/// 켜진 뒤 쉬는 틈에 알맹이를 브라우저에도 받아 둠 — 본체가 꺼져도 도형이 보이고 내려받기 저장이 온전하게
pub fn keep_later() {
    if !pg::server() || vq::print_win() { return; }
    let l: Vec<String> = BASE.with(|b| b.borrow().iter().filter(|s| !POOL.with(|p| p.borrow().contains_key(*s))).cloned().collect());
    if l.is_empty() { return; }
    let c = Closure::once_into_js(move || spawn_local(async move { let _ = call("blobKeep", &[json!(l).to_string().into()]).await; }));
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 2500);
}
/// 도형 자료의 알맹이
pub fn svg(d: &Value) -> Rc<String> {
    let s = d["svg"].as_str().unwrap_or("");
    if is_ref(s) { get(s).unwrap_or_default() } else { Rc::new(s.to_string()) }
}
pub fn full(d: &Value) -> Value { let mut d = d.clone(); if v2614::is_shape(&d) { match d["svg"].as_str().filter(|s| is_ref(s)) { Some(r) => if let Some(s) = get(r) { d["svg"] = json!(*s); }, None => {} } } d }
/// 본체가 도형을 이름으로 보낸 화면인가 (파일로 열었거나 지난번 화면이면 본체는 그 이름을 모름)
fn lite() -> bool { pg::server() && Reflect::get(&win(), &"__pasLite".into()).map(|v| !v.is_undefined()).unwrap_or(false) }
/// 저장할 글: 배치표에 있던 도형은 이름 그대로 두고(본체가 쓰면서 알맹이를 넣음), 화면에서 만든 것만 넣음
pub fn lean(d: &Value) -> Value { if v2614::is_shape(d) && !d["svg"].as_str().map(|s| lite() && BASE.with(|b| b.borrow().contains(s))).unwrap_or(false) { full(d) } else { d.clone() } }
pub fn expand_lean(mut st: Value) -> Value {
    if let Some(o) = st["dat"].as_object_mut() { for d in o.values_mut() { if v2614::is_shape(d) { *d = lean(d); } } }
    st
}
/// 배치표(쪽) 속 도형을 모두 알맹이로
pub fn full_plan(plan: &mut Value) {
    for b in plan["쪽"].as_array_mut().into_iter().flatten().filter_map(|p| p["블록"].as_array_mut()).flatten() { if b["자료"].is_object() && v2614::is_shape(&b["자료"]) { b["자료"] = full(&b["자료"]); } }
}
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
    for (k, d) in st.dat.iter_mut() { if d["svg"].as_str().map(|s| is_ref(s) && !known(s)).unwrap_or(false) { if let Some(o) = orig.get(k) { *d = o.clone(); } } }
}
/// 브라우저 보관 자리가 꽉 참 — 한 번만 알림
pub fn full_warn() { if !WARN.with(|w| w.replace(true)) { toast(words::QUOTA_FULL); } }
