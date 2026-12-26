//! v2.6.20 저장 지키기 — 못 찾은 그림의 정보 · 서랍에서 뺀 그림 · 통합정보까지 보는 「저장 안 함」 · 어디서나 Ctrl+S · 옛 화면 알림
use super::*;

fn ls() -> Option<web_sys::Storage> { win().local_storage().ok().flatten() }
pub fn hash(t: &str) -> String { let mut h: u64 = 0xcbf29ce484222325; for b in t.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); } format!("{:016x}", h) }

// ───────────────────────── 못 찾은 그림: 파일이 없어도 문서에는 연결을 남김 ─────────────────────────
thread_local! {
    static LOST: RefCell<BTreeMap<String, Value>> = const { RefCell::new(BTreeMap::new()) };
    static SET0: RefCell<String> = const { RefCell::new(String::new()) };
    static WAIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static SAVING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static OLD_OK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// 켤 때: 문서에는 그림이 있는데 읽지 못한 칸
pub fn find_lost(plan: &Value, imgs: &BTreeMap<String, Img>) {
    let mut m = BTreeMap::new();
    for (p, pg) in plan["쪽"].as_array().into_iter().flatten().enumerate() {
        for (b, bl) in pg["블록"].as_array().into_iter().flatten().enumerate() {
            let k = format!("{}_{}", p, b);
            if bl["그림"].is_object() && !imgs.contains_key(&k) { m.insert(k, bl["그림"].clone()); }
        }
    }
    LOST.with(|l| *l.borrow_mut() = m);
}
/// 문서를 불러왔는데 그림 파일이 없는 칸 — 그 문서에 적힌 그림 정보를 기억
pub fn lose(k: &str, id: &str, plan: &Value) {
    let hit = plan["쪽"].as_array().into_iter().flatten().flat_map(|p| p["블록"].as_array().into_iter().flatten())
        .map(|b| &b["그림"]).find(|g| g.is_object() && save::old_id(sv(&g["파일"]).rsplit('/').next().unwrap_or("")).as_deref() == Some(id)).cloned();
    if let Some(g) = hit { LOST.with(|l| { l.borrow_mut().insert(k.to_string(), g); }); }
}
/// 못 찾은 그림의 정보. 옮기거나 복사한 칸은 원래 칸(from)의 것
pub fn lost(k: &str, from: Option<&str>) -> Option<Value> { LOST.with(|l| { let l = l.borrow(); l.get(k).or_else(|| from.and_then(|f| l.get(f))).cloned() }) }

// ───────────────────────── 서랍에서 뺀 그림: 바로 지우지 않고 14일 두었다가 지움 ─────────────────────────
const BIN: &str = "pas-img-bin";
const KEEP_MS: f64 = 14.0 * 86_400_000.0;
fn bin() -> Map<String, Value> { ls().and_then(|s| s.get_item(BIN).ok().flatten()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
fn put_bin(m: &Map<String, Value>) { if let Some(s) = ls() { let _ = if m.is_empty() { s.remove_item(BIN) } else { s.set_item(BIN, &Value::Object(m.clone()).to_string()) }; } }
/// 그림을 쓰는 곳 수 (칸 + 여러 조각 칸의 조각)
pub fn uses(a: &App) -> BTreeMap<String, usize> {
    let mut u: BTreeMap<String, usize> = BTreeMap::new();
    for (k, s) in &a.s.img { if let Some(s) = s { if a.live(k) { *u.entry(s.clone()).or_default() += 1; } } }
    for (k, d) in &a.s.dat { if a.live(k) { for s in kan::part_srcs(d) { *u.entry(s).or_default() += 1; } } }
    u
}
/// 서랍에 안 보일 그림 (뺐고, 지금 쓰는 곳도 없음)
pub fn hidden(a: &App) -> HashSet<String> { let u = uses(a); bin().into_iter().map(|(k, _)| k).filter(|k| a.imgs.contains_key(k) && !u.contains_key(k)).collect() }
pub fn bin_row(n: usize) -> String { if n == 0 { String::new() } else { format!(r#"<button class="sm binback" style="grid-column:1/-1" title="서랍에서 뺀 그림은 14일 동안 남아 있습니다">뺀 그림 {}장 다시 보이기</button>"#, n) } }
fn drop_img(id: &str) {
    let mut m = bin(); m.insert(id.to_string(), json!(now_ms())); put_bin(&m);
    let n = with(|a| {
        let n = uses(a).get(id).copied().unwrap_or(0);
        if n > 0 {
            a.snap();
            for (k, v) in a.s.img.iter_mut() { if v.as_deref() == Some(id) { *v = None; a.s.view.remove(k); } }
            for d in a.s.dat.values_mut() { for p in d.get_mut("칸").and_then(|v| v.as_array_mut()).into_iter().flatten() { if p["src"].as_str() == Some(id) { if let Some(o) = p.as_object_mut() { o.remove("src"); o.remove("그림"); } } } }
            a.render_all(); a.save();
        }
        // 잠긴 칸은 그대로 남음 → 서랍에도 남김 (까닭은 잠금 안내가 알림)
        if uses(a).contains_key(id) { let mut m = bin(); m.remove(id); put_bin(&m); a.draw_tray(); return usize::MAX; }
        a.draw_tray();
        n
    }).unwrap_or(0);
    if n == usize::MAX { return; }
    toast(if n > 0 { "서랍과 칸에서 그림을 뺐습니다 (되돌리기로 복구)" } else { "서랍에서 뺐습니다 — 서랍 맨 아래 「다시 보이기」로 되살릴 수 있습니다" });
}
pub fn tray_click(e: &MouseEvent) {
    if closest(&e.target(), ".binback").is_some() { put_bin(&Map::new()); with(|a| a.draw_tray()); return; }
    let Some(rm) = closest(&e.target(), ".rm") else { return };
    let id = rm.closest(".th").ok().flatten().map(|t| data(&t, "s")).unwrap_or_default();
    if id.is_empty() { return; }
    let (n, name) = with(|a| (uses(a).get(&id).copied().unwrap_or(0), a.imgs.get(&id).map(|i| i.label.clone()).unwrap_or_default())).unwrap_or_default();
    if n == 0 { drop_img(&id); return; }
    ui::confirm("쓰는 중인 그림을 뺄까요?", &format!("「{}」 그림은 {}곳에서 쓰는 중입니다. 빼면 그 칸도 비게 됩니다.\n되돌리기(Ctrl+Z)로 다시 살릴 수 있습니다.", name, n), "빼기", true, move || drop_img(&id));
}
/// 켤 때: 14일 지난 것만, 브라우저에 남은 작업 · 자동 저장이 쓰지 않을 때 정말 지움
pub async fn sweep() {
    let mut m = bin();
    let old: Vec<String> = m.iter().filter(|(_, t)| now_ms() - t.as_f64().unwrap_or(f64::MAX) > KEEP_MS).map(|(k, _)| k.clone()).collect();
    if old.is_empty() { return; }
    let mut all = String::new();
    if let Some(s) = ls() { for i in 0..s.length().unwrap_or(0) { if let Some(k) = s.key(i).ok().flatten().filter(|k| k.starts_with("pas-sian-rs:")) { all += &s.get_item(&k).ok().flatten().unwrap_or_default(); } } }
    for i in 1..=crate::save::AUTO_N { let Ok(v) = call("autoGet", &[JsValue::from_f64(i as f64)]).await else { return }; all += &v.as_string().unwrap_or_default(); }
    for id in old { if all.contains(&id) { continue; } if call("idbDel", &[id.clone().into()]).await.is_ok() { m.remove(&id); } }
    put_bin(&m);
}

// ───────────────────────── 저장 안 함: 칸뿐 아니라 통합정보도 ─────────────────────────
pub fn set_sig() -> String { hash(&info::set_now().to_string()) }
/// 켜기가 끝났을 때의 통합정보를 「손대지 않은 처음」으로 (새로고침해도 처음 것 그대로)
pub fn mark_start() {
    let Some(k) = with(|a| format!("{}:설정처음", a.key)) else { return };
    let now = set_sig();
    let v = ls().and_then(|s| s.get_item(&k).ok().flatten()).unwrap_or_else(|| { if let Some(s) = ls() { let _ = s.set_item(&k, &now); } now });
    SET0.with(|s| *s.borrow_mut() = v);
    with(|a| a.count());
}
/// 통합정보가 처음과 다른가 (아직 켜는 중이면 아니오)
pub fn set_changed() -> bool { set_differs(&set_sig()) }
pub fn set_differs(now: &str) -> bool { SET0.with(|s| { let s = s.borrow(); !s.is_empty() && *s != now }) }
/// 통합정보가 바뀐 뒤 「저장 안 함」 글을 다시 셈 (한꺼번에 한 번)
pub fn recount() {
    if SET0.with(|s| s.borrow().is_empty()) || WAIT.with(|w| w.replace(true)) { return; }
    let c = Closure::once_into_js(|| { WAIT.with(|w| w.set(false)); with(|a| a.count()); });
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0);
}

// ───────────────────────── Ctrl+S: 글을 쓰는 중에도 ─────────────────────────
/// 저장은 한 번에 하나. 끝나면(중간에 돌아가도) 저절로 풀림
pub struct Saving;
impl Drop for Saving { fn drop(&mut self) { SAVING.with(|s| s.set(false)); } }
pub fn begin_save() -> Option<Saving> { if SAVING.with(|s| s.replace(true)) { None } else { Some(Saving) } }
pub fn wire() {
    hub::cap::<KeyboardEvent>("keydown", |e| {
        if !(e.ctrl_key() || e.meta_key()) || e.alt_key() || e.shift_key() || !(e.code() == "KeyS" || e.key().eq_ignore_ascii_case("s")) { return; }
        e.prevent_default(); e.stop_propagation();
        if e.repeat() { return; }
        // 쓰던 글 · 값을 먼저 확정 (한글 조합도 여기서 끝남) → 그다음 저장
        if let Some(x) = doc().active_element().and_then(|x| x.dyn_into::<HtmlElement>().ok()) {
            if x.id() != "clIn" && (x.is_content_editable() || matches!(x.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")) { let _ = x.blur(); }
        }
        let c = Closure::once_into_js(save::quick_save);
        let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 60);
    });
}

// ───────────────────────── 문서를 못 열어 옛 화면을 띄웠을 때 ─────────────────────────
fn old_msg() -> String { Reflect::get(&win(), &"__pasResume".into()).ok().filter(|v| v.is_object()).and_then(|r| Reflect::get(&r, &"old".into()).ok()).and_then(|v| v.as_string()).unwrap_or_default() }
pub fn old_notice() {
    let m = old_msg();
    if m.is_empty() || vq::print_win() || q("#oldBar").is_some() { return; }
    let b = create("div", ""); b.set_id("oldBar");
    b.set_attribute("style", "position:fixed;left:50%;transform:translateX(-50%);top:92px;z-index:9000;max-width:720px;background:#7A2E22;color:#fff;border-radius:8px;padding:10px 14px;font-size:13px;line-height:1.5;box-shadow:0 6px 24px rgba(0,0,0,.35);display:flex;gap:12px;align-items:flex-start").ok();
    b.set_inner_html(&format!(r#"<span>{}</span><button style="flex:none">닫기</button>"#, esc(&m)));
    if let Some(d) = doc().body() { d.append_child(&b).ok(); }
    listen::<MouseEvent>(&b.clone(), "click", None, move |e| { if closest(&e.target(), "button").is_some() { b.remove(); } });
}
/// 옛 화면에서 처음 저장할 때 한 번 물음. true = 묻고 있음 (이번 저장은 하지 않음)
pub fn ask_old() -> bool {
    if old_msg().is_empty() || OLD_OK.with(|o| o.get()) { return false; }
    ui::confirm("옛 문서를 저장할까요?", "지금 화면은 가장 최근 문서가 아니라 지난번에 열었던 문서입니다. 저장하면 이 내용이 새 문서로 만들어지고, 다음에 켤 때 이 문서가 열립니다.", "저장", false, || { OLD_OK.with(|o| o.set(true)); save::quick_save(); });
    true
}
