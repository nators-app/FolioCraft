//! AI의 눈과 손 (화면 쪽) — 허브(src/hub.rs)와 웹소켓 한 줄로 이어져, 이름 붙은 일을 받아 하고 답함
//! 눈: 화면.보기 · 페이지.읽기 · 페이지.찍기 · 문제/글/단추.찾기 · 문서.꺼내기 / 귀: 고름 · 고침 · 도장 · 저장을 허브로 알림 / 입: 말.하기 · 말.지우기
//! 손: 페이지.가기 · 칸.고르기 · 누르기 · 끌기 · 입력 · 명령.바로 · 내것.되돌리기 — 작가가 화면에서 허락한 30분 동안만
//! - 「AI가 보는 중 / 움직이는 중」 띠와 「멈추기」(움직이는 중에는 Esc도)
//! - 작가가 만지는 동안(누르고 있음 · 글 쓰는 중 · 1.5초 안에 만짐)에는 화면을 움직이는 일을 미룸
//! - 손이 닿는 곳은 `REACH` 안뿐 (저장 · 내보내기 · 제안 받기 · 물음 창 · AI 설정은 못 누름). 허락 단추는 사람이 진짜로 누른 것만 들음
use super::*;
use std::cell::Cell;
use std::hash::{Hash, Hasher};
use web_sys::{MessageEvent, WebSocket};

const SNAP: &str = include_str!("snap.js");
const HANDJS: &str = include_str!("hand.js");
const TYPEJS: &str = include_str!("type.js");
const QUIET_MS: f64 = 1500.0;
thread_local! {
    static WS: RefCell<Option<WebSocket>> = const { RefCell::new(None) };
    /// 허브가 알려 준 상태
    static LEVEL: RefCell<String> = RefCell::new("보기".into());
    static STOP: Cell<bool> = const { Cell::new(false) };
    /// 작가가 마지막으로 만진 때 · 누르고 있음
    static TOUCH: Cell<f64> = const { Cell::new(-1e9) };
    /// 작가가 마지막으로 글쇠를 누른 때 (명령어 창처럼 저절로 커서가 간 입력칸은 「쓰는 중」이 아님)
    static KEY: Cell<f64> = const { Cell::new(-1e9) };
    /// AI의 손이 마지막으로 움직인 때 · 지금 움직이는 중
    static HANDT: Cell<f64> = const { Cell::new(-2e9) };
    static MOVING: Cell<bool> = const { Cell::new(false) };
    static DOWN: Cell<bool> = const { Cell::new(false) };
    static SENT: Cell<f64> = const { Cell::new(0.0) };
    static GONE: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
    /// AI가 마지막으로 바로 고친 뒤의 화면 지문 (그대로면 다음 고침도 같은 되돌리기 한 자리로)
    static MINE: Cell<u64> = const { Cell::new(0) };
    static LAST: RefCell<String> = const { RefCell::new(String::new()) };
    static HIDE: Cell<i32> = const { Cell::new(0) };
    /// 작가가 띠를 닫은 뒤, 이어지는 같은 일의 알림을 받지 않는 때까지
    static SHUT: Cell<f64> = const { Cell::new(-1e9) };
    static WHO: RefCell<String> = RefCell::new("AI".into());
    /// 허브가 붙여 준 이 창의 이름
    static NAME: RefCell<String> = const { RefCell::new(String::new()) };
}
/// 이어져 있지 않으면 빈 글 (「AI와 대화」가 자기 창만 움직이게 함께 보냄)
pub fn win_name() -> String { NAME.with(|n| n.borrow().clone()) }
fn perf() -> f64 { win().performance().map(|p| p.now()).unwrap_or(0.0) }
fn send(v: Value) { if memweb::ai() { webhub::from_screen(v); return; } WS.with(|w| { if let Some(w) = w.borrow().as_ref() { if w.ready_state() == WebSocket::OPEN { let _ = w.send_with_str(&v.to_string()); } } }); }
async fn sleep(ms: i32) { let p = Promise::new(&mut |ok, _| { let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(&ok, ms); }); let _ = JsFuture::from(p).await; }
fn mark(a: &App) -> u64 { let mut h = std::collections::hash_map::DefaultHasher::new(); a.sig().hash(&mut h); info::set_now().to_string().hash(&mut h); h.finish() }
/// 지금 화면이 딛고 있는 파일 (저장했으면 그 파일)
fn file_now() -> String {
    Reflect::get(&win(), &"__savedName".into()).ok().and_then(|v| v.as_string()).filter(|s| !s.is_empty()).or_else(|| with(|a| a.plan_name.clone())).unwrap_or_default()
}

// ───────────────────────── 양보 ─────────────────────────
/// 작가가 지금 만지는 중이면 까닭
fn busy() -> Option<&'static str> {
    let (touch, key, now) = (TOUCH.with(|x| x.get()), KEY.with(|x| x.get()), perf());
    // AI의 손이 만든 커서 · 끌기는 작가의 것이 아님
    let ours = HANDT.with(|x| x.get()) > touch.max(key);
    if DOWN.with(|d| d.get()) || (!ours && with(|a| a.drag.is_some()).unwrap_or(true)) { return Some("작가님이 끌고 있음"); }
    if let Some(e) = doc().active_element().filter(|_| !ours) {
        let t = e.tag_name();
        if e.get_attribute("contenteditable").as_deref() == Some("true") || ((t == "INPUT" || t == "TEXTAREA") && now - key < 5_000.0) { return Some("작가님이 글을 쓰는 중"); }
    }
    if now - touch < QUIET_MS { return Some("작가님이 방금 만짐"); }
    None
}
/// 지금 멈춰야 하면 까닭
fn halted(n: u64) -> Option<Value> { if STOP.with(|s| s.get()) || GONE.with(|g| g.borrow().contains(&n)) { Some(json!({"됨": false, "꼴": "멈춤", "까닭": "작가님이 멈췄습니다"})) } else { None } }
async fn yield_to(limit: f64, n: u64) -> Result<(), Value> {
    let t0 = perf();
    loop {
        if let Some(e) = halted(n) { return Err(e); }
        let Some(why) = (if MOVING.with(|m| m.get()) { Some("AI가 앞의 일을 하는 중") } else { busy() }) else { return Ok(()) };
        if perf() - t0 > limit { return Err(json!({"됨": false, "꼴": "양보", "까닭": format!("{} — 화면을 움직이지 않고 기다렸습니다. 잠시 뒤 다시 부르거나, 화면을 움직이지 않는 일(screen_shot · screen_read · apply_commands 제안)을 먼저 하세요.", why)})); }
        bar_job(&format!("{} — AI가 기다립니다", why), true);
        sleep(200).await;
    }
}

// ───────────────────────── 띠 ─────────────────────────
const CSS: &str = r#"#aiBar{position:fixed;left:50%;transform:translateX(-50%);bottom:16px;z-index:998;display:none;align-items:center;gap:10px;max-width:min(860px,calc(92vw/var(--uiz,1)));background:var(--sf,#fff);color:var(--t1,#171D1F);border:1.5px solid #E0A23A;border-radius:10px;padding:7px 8px 7px 14px;font-size:13px;box-shadow:0 8px 26px rgba(0,0,0,.18)}
#aiBar.on{display:flex}body.aion .toast{bottom:154px!important}#aiBar .d{width:9px;height:9px;border-radius:50%;background:#E0A23A;flex:none}#aiBar.run .d{animation:aid 1s infinite alternate}@keyframes aid{to{opacity:.25}}
#aiBar.stop{border-color:#C23B33}#aiBar.stop .d{background:#C23B33;animation:none}#aiBar .t{overflow:hidden;text-overflow:ellipsis;white-space:nowrap;min-width:120px}
#aiBar button,#aiBar select{font:inherit;border:1px solid var(--line2,#ccd);border-radius:7px;background:transparent;color:inherit;padding:4px 10px;cursor:pointer;white-space:nowrap}#aiBar .st{background:#C23B33;border-color:#C23B33;color:#fff;font-weight:700}#aiBar .cx{border:0;padding:2px 8px;font-size:18px;line-height:1.2;opacity:.75}#aiBar .cx:hover,#aiBar .cx:focus-visible{opacity:1;background:var(--line2,#ccd)}#aiBar.stop .st{background:#2E6E79;border-color:#2E6E79}
.aibox{position:absolute;pointer-events:none;border:calc(2px/var(--z,1)) solid #E0A23A;box-shadow:0 0 0 calc(3px/var(--z,1)) rgba(224,162,58,.28);z-index:90;border-radius:2px}
.aisay{position:absolute;z-index:91;transform-origin:0 0;transform:scale(calc(1/var(--z,1)));width:max-content;max-width:300px;background:#1B272B;color:#fff;border-radius:9px;padding:9px 30px 9px 12px;font:13px/1.45 Pretendard,sans-serif;box-shadow:0 6px 20px rgba(0,0,0,.3);white-space:pre-wrap}
.aisay b{color:#F0C46E;margin-right:6px}.aisay .x{position:absolute;right:5px;top:3px;border:0;background:none;color:#fff;font-size:16px;cursor:pointer;padding:2px 6px}
#aiFile{position:fixed;left:50%;transform:translateX(-50%);bottom:56px;z-index:141;background:#1B272B;color:#fff;border-radius:10px;padding:10px 14px;font-size:13px;box-shadow:0 6px 24px rgba(0,0,0,.35);display:flex;gap:10px;align-items:center}#aiFile button{font:inherit;border:1px solid #6b7b7f;border-radius:6px;background:transparent;color:#fff;padding:4px 10px;cursor:pointer}
#aiAsk{position:fixed;left:50%;transform:translateX(-50%);z-index:999;width:min(460px,calc(92vw/var(--uiz,1)));box-sizing:border-box;background:var(--sf,#fff);color:var(--t1,#171D1F);border:1.5px solid #E0A23A;border-radius:12px;padding:14px 16px;font-size:13px;line-height:1.5;box-shadow:0 12px 36px rgba(0,0,0,.28)}#aiAsk b{display:block;font-size:14px;margin-bottom:4px}#aiAsk p{margin:0 0 10px}#aiAsk div{display:flex;gap:8px;justify-content:flex-end}#aiAsk button{font:inherit;border:1px solid var(--line2,#ccd);border-radius:7px;background:transparent;color:inherit;padding:6px 12px;cursor:pointer}#aiAsk .yes{background:#2E6E79;border-color:#2E6E79;color:#fff;font-weight:700}
#aiPtr{position:fixed;z-index:997;pointer-events:none;width:22px;height:22px;margin:-11px 0 0 -11px;border-radius:50%;border:2px solid #E0A23A;background:rgba(224,162,58,.35);box-sizing:border-box}#aiPtr.off{opacity:0;transition:opacity 1.2s}
body.prt #aiAsk,body.prt #aiPtr,body.prt #aiBar,body.prt #aiFile,body.prt .aibox,body.prt .aisay{display:none!important}@media print{#aiAsk,#aiPtr,#aiBar,#aiFile,.aibox,.aisay{display:none!important}}"#;
/// AI가 하는 일의 알림. 작가가 닫은 띠는 AI가 보기만 하는 동안 다시 뜨지 않음 (직접 움직이는 동안은 늘 보임)
fn bar_job(t: &str, run: bool) {
    let shut = SHUT.with(|x| x.get());
    if perf() < shut && LEVEL.with(|l| *l.borrow() != "손") { SHUT.with(|x| x.set(perf() + 40_000.0)); return; }
    bar(t, run);
}
fn bar(t: &str, run: bool) {
    SHUT.with(|x| x.set(-1e9));
    let Some(b) = q("#aiBar") else { return };
    if let Some(u) = b.query_selector(".un").ok().flatten() { css(&u, "display", if MINE.with(|m| m.get()) != 0 { "" } else { "none" }); }
    let stop = STOP.with(|s| s.get());
    if stop && run { return; }
    // 명령어 창 위에 (떼어 놓았거나 없으면 맨 아래)
    let up = q("#cl:not(.fl)").map(|c| he(&c).offset_height()).unwrap_or(0) + if q("#stampBar.on").is_some() { 62 } else { 12 };
    css(&b, "bottom", &format!("{}px", up));
    if let Some(d) = doc().body() { cls(&d, "aion", true); }
    cls(&b, "on", true); cls(&b, "run", run); cls(&b, "stop", stop); if let Some(d) = q("#aiPtr") { cls(&d, "off", !run); }
    if let Some(e) = b.query_selector(".t").ok().flatten() { e.set_text_content(Some(t)); e.set_attribute("title", t).ok(); }
    if let Some(e) = b.query_selector(".st").ok().flatten() { e.set_text_content(Some(if stop { "다시 맡기기" } else if handy() { "멈추기 (Esc)" } else { "멈추기" })); }
    if let Some(e) = b.query_selector("select").ok().flatten().and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok()) { LEVEL.with(|l| e.set_value(&l.borrow())); }
    // 멈춤 알림은 12초, 일이 끝나고는 40초 조용하면 띠를 접음
    fold_in(if stop { 12_000 } else if run { 120_000 } else { 40_000 });
}
fn fold() {
    HIDE.with(|h| win().clear_timeout_with_handle(h.get()));
    if let Some(b) = q("#aiBar") { cls(&b, "on", false); }
    if let Some(d) = doc().body() { cls(&d, "aion", false); }
}
/// 띠에 마우스를 올려 두었거나 고르는 중이면 접지 않고 조금 더 기다림
fn fold_in(ms: i32) {
    HIDE.with(|h| win().clear_timeout_with_handle(h.get()));
    let c = Closure::once_into_js(|| if q("#aiBar:hover,#aiBar select:focus").is_some() { fold_in(4_000) } else { fold() });
    HIDE.with(|h| h.set(win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), ms).unwrap_or(0)));
}
fn build() {
    if let Some(h) = q("head") { let s = create("style", ""); s.set_text_content(Some(CSS)); h.append_child(&s).ok(); }
    let b = create("div", ""); b.set_id("aiBar"); b.set_attribute("role", "status").ok();
    b.set_inner_html(r#"<span class="d"></span><span class="t"></span><select aria-label="AI가 어디까지 할 수 있나" title="PAS에 연결된 모든 AI(PC의 AI 앱 · AI와 대화)에 걸립니다.&#10;보기만: 화면을 보고, 고칠 것은 제안으로 냄&#10;직접 움직이기: 30분 동안 화면에서 직접 고침&#10;화면 못 보게: 화면은 못 보고, 저장된 문서만 읽음&#10;명령 창의 CLI는 막지 않습니다."><option value="보기">보기만 (고칠 것은 제안으로)</option><option value="손">직접 움직이기 (30분)</option><option value="끔">화면 못 보게</option></select><button type="button" class="un" title="AI가 바로 고친 것을 한 번에 되돌립니다">AI가 고친 것 되돌리기</button><button type="button" class="st" title="멈추기: 화면을 보는 것도, 열린 문서를 읽거나 제안하는 것도 모두 거절합니다.&#10;다시 맡기거나 PAS를 새로 켜면 풀립니다."></button><button type="button" class="cx" title="이 띠를 닫습니다. AI 메뉴의 「AI에게 화면 맡기기」로 다시 엽니다" aria-label="띠 닫기">×</button>"#);
    if let Some(u) = b.query_selector(".un").ok().flatten() { css(&u, "display", "none"); }
    if memweb::ai() { if let Some(s) = b.query_selector("select").ok().flatten() { s.set_attribute("title", words::AIBAR_WEB).ok(); } }
    if let Some(x) = doc().body() { x.append_child(&b).ok(); }
    listen::<MouseEvent>(&b, "click", None, |e| {
        if !e.is_trusted() { return; }
        if closest(&e.target(), ".cx").is_some() {
            if let Some(a) = doc().active_element().and_then(|a| a.dyn_into::<web_sys::HtmlElement>().ok()) { let _ = a.blur(); }
            SHUT.with(|x| x.set(perf() + 40_000.0)); fold();
        }
        else if closest(&e.target(), ".st").is_some() { if STOP.with(|s| s.get()) { send(json!({"꼴": "다시맡기기"})); } else { stop(); } }
        else if closest(&e.target(), ".un").is_some() { toast(match undo_mine() { Ok(_) => "AI가 화면에서 한 것을 한 번에 되돌렸습니다", Err(_) => "그 뒤에 손으로 고친 것이 있어 Ctrl+Z로 하나씩 되돌려 주세요" }); bar("AI가 한 것을 되돌렸습니다", false); }
    });
    if let Some(s) = b.query_selector("select").ok().flatten() { listen::<web_sys::Event>(&s, "change", None, |e| { if !e.is_trusted() { return; } if let Some(s) = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlSelectElement>().ok()) { send(json!({"꼴": "허용", "단계": s.value()})); let _ = s.blur(); } }); }
}
/// 멈추기: 화면이 먼저 스스로 멈추고 허브에 알림 (줄이 끊겨 있어도 이 창은 멈춤)
fn stop() { STOP.with(|s| s.set(true)); if let Some(d) = q("#aiPtr") { d.remove(); } unask(); send(json!({"꼴": "멈추기"})); clear_say(); bar(STOPPED, false); }

/// AI가 화면을 움직이는 중이거나 방금(10초 안) 움직였나 — 이때만 Esc가 「멈추기」
fn handy() -> bool { MOVING.with(|m| m.get()) || perf() - HANDT.with(|x| x.get()) < 10_000.0 }
/// 손을 써도 되는지 묻는 창
fn ask_hand(who: &str, what: &str) {
    unask();
    let b = create("div", ""); b.set_id("aiAsk"); b.set_attribute("role", "alertdialog").ok();
    b.set_inner_html(r#"<b></b><p></p><div><button type="button" class="no">안 함</button><button type="button" class="yes">30분 동안 허락</button></div>"#);
    let put = |s: &str, t: String| if let Some(e) = b.query_selector(s).ok().flatten() { e.set_text_content(Some(&t)); };
    put("b", format!("{}가 화면을 직접 움직이려고 합니다", who));
    put("p", format!("하려는 일: {}. 허락하면 30분 동안 칸을 고르고, 누르고, 끌고, 글을 넣을 수 있습니다. 되돌리기(Ctrl+Z)로 풀 수 있고, 저장 · 내보내기 · 제안 받기 · 잠금은 하지 못합니다.", what));
    let up = q("#cl:not(.fl)").map(|c| he(&c).offset_height()).unwrap_or(0) + 64;
    css(&b, "bottom", &format!("{}px", up));
    if let Some(body) = doc().body() { body.append_child(&b).ok(); }
    listen::<MouseEvent>(&b, "click", None, |e| {
        if !e.is_trusted() { return; }
        if closest(&e.target(), ".yes").is_some() { unask(); TOUCH.with(|t| t.set(-1e9)); send(json!({"꼴": "허용", "단계": "손"})); }
        else if closest(&e.target(), ".no").is_some() { unask(); send(json!({"꼴": "거절"})); bar("화면을 직접 움직이지 못하게 했습니다. 고칠 것은 제안으로 받습니다", false); }
    });
    bar(&format!("{}가 화면을 직접 움직여도 되는지 묻습니다", who), false);
}
fn unask() { if let Some(b) = q("#aiAsk") { b.remove(); } }

// ───────────────────────── 일 ─────────────────────────
fn pg(v: &Value) -> Result<usize, String> {
    let n = with(|a| a.plan["쪽"].as_array().map(|x| x.len()).unwrap_or(0)).unwrap_or(0);
    match v["페이지"].as_u64() { None => Ok(with(|a| a.cur).unwrap_or(0)), Some(p) if p >= 1 && p as usize <= n => Ok(p as usize - 1), Some(p) => Err(format!("{}페이지가 없습니다 (1~{})", p, n)) }
}
fn kan_of(a: &App, x: &str) -> Result<String, String> {
    if a.s.geo.contains_key(x) && a.live(x) { return Ok(x.into()); }
    a.s.tag.iter().find(|(k, t)| t.as_str() == x && a.live(k)).map(|(k, _)| k.clone()).ok_or(format!("칸 「{}」을(를) 찾지 못함", x))
}
/// 지금 화면 그대로 (칸 번호도 화면 것). 저장본은 뺀 칸만큼 번호가 당겨지므로 저장용 문서(pack_doc)를 여기 쓰면 안 됨
fn live_doc() -> Option<pas_core::PasDoc> { with(|a| pas_core::PasDoc { v: json!({"PAS문서": 1, "판번호": 1, "배치표": a.plan, "편집": pool::expand(serde_json::to_value(&a.s).unwrap_or_default()), "통합정보": info::set_now(), "기록": []}) }) }
fn look() -> Value {
    let (file, now) = (file_now(), busy()); // App을 빌리기 전에
    let tab = doc().body().and_then(|b| b.get_attribute("data-tab")).unwrap_or_default();
    with(|a| {
        let sel = multi::targets(a);
        json!({"파일": file, "저장안함": a.unexported(), "보는곳": match tab.as_str() { "info" => "통합정보".into(), "all" => "전체".to_string(), t => format!("묶음 {}", t) },
            "페이지": a.cur + 1, "쪽": a.cur, "페이지이름": a.plan["쪽"][a.cur]["이름"], "페이지수": a.plan["쪽"].as_array().map(|x| x.len()),
            "고른칸": sel.iter().map(|k| json!({"칸": k, "이름표": a.s.tag.get(k), "이름": chk::name_of(a, k), "종류": a.kind_of(k), "페이지": a.page_of(k) + 1, "mm": v269::rect(a, k), "잠금": hub::lock_of(&a.s, k, a.page_of(k)), "글": kan::text_of(a, k).chars().take(200).collect::<String>()})).collect::<Vec<_>>(),
            "방식": match a.mode { Mode::View => "보기", Mode::Img => "그림", Mode::Blk => "칸" }, "확대": (view::zoom() * 100.0).round(), "도장수": a.s.stamp.len(), "되돌릴수": a.undo.len(), "작가": now})
    }).unwrap_or(Value::Null)
}
/// 코: 화면에서 재는 검사 + 실제 자리(mm) 겹침 + 깨진 그림 + 끝선 어긋남
fn sniff(only: Option<usize>) -> Value {
    let mut out: Vec<Value> = chk::run_list().as_array().cloned().unwrap_or_default().into_iter().filter(|x| x["종류"] != "겹침").collect();
    with(|a| {
        let n = a.plan["쪽"].as_array().map(|x| x.len()).unwrap_or(0);
        for p in (0..n).filter(|p| only.map(|o| o == *p).unwrap_or(true)) {
            let ks = a.page_keys(p);
            let r: Vec<[f64; 4]> = ks.iter().map(|k| v269::rect(a, k)).collect();
            let z = |k: &String| a.s.sty.get(k).and_then(|s| s["z"].as_i64()).unwrap_or(0);
            for i in 0..ks.len() { for j in i + 1..ks.len() {
                let (x, y) = (r[i], r[j]);
                let (w, h) = ((x[0] + x[2]).min(y[0] + y[2]) - x[0].max(y[0]), (x[1] + x[3]).min(y[1] + y[3]) - x[1].max(y[1]));
                if w > 0.3 && h > 0.3 && z(&ks[i]) == z(&ks[j]) { out.push(json!({"종류": "겹침", "쪽": p + 1, "칸": ks[i], "칸2": ks[j], "말": format!("{}와(과) {}이(가) {:.1}×{:.1}mm 겹칩니다", chk::name_of(a, &ks[i]), chk::name_of(a, &ks[j]), w, h)})); }
            } }
            for (nm, f) in [("왼쪽", 0usize), ("오른쪽", 1), ("위", 2), ("아래", 3)] {
                let e = |m: &[f64; 4]| match f { 0 => m[0], 1 => m[0] + m[2], 2 => m[1], _ => m[1] + m[3] };
                let mut v: Vec<(f64, &String)> = r.iter().zip(ks.iter()).map(|(m, k)| (e(m), k)).collect();
                v.sort_by(|a, b| a.0.total_cmp(&b.0));
                for w in v.windows(2) { let d = w[1].0 - w[0].0; if d > 0.15 && d < 1.2 { out.push(json!({"종류": "끝선", "쪽": p + 1, "칸": w[0].1, "칸2": w[1].1, "말": format!("{} · {}의 {} 끝선이 {:.1}mm 어긋납니다", chk::name_of(a, w[0].1), chk::name_of(a, w[1].1), nm, d)})); } }
            }
            if let Some(sh) = sheet_of(p) { for im in qa_in(&sh, ".blk img") { if let Ok(i) = im.dyn_into::<HtmlImageElement>() { if i.complete() && i.natural_width() == 0 && !i.src().is_empty() { let k = i.closest(".blk[data-k]").ok().flatten().map(|b| data(&b, "k")).unwrap_or_default(); out.push(json!({"종류": "깨진그림", "쪽": p + 1, "칸": k, "말": format!("{}의 그림을 읽지 못했습니다", chk::name_of(a, &k))})); } } } }
        }
    });
    let mut v: Vec<Value> = out.into_iter().filter(|x| only.map(|o| x["쪽"] == json!(o + 1)).unwrap_or(true)).collect();
    for x in &mut v { let p = x["쪽"].as_u64().unwrap_or(1); if let Some(o) = x.as_object_mut() { o.remove("쪽"); o.insert("페이지".into(), json!(p)); } }
    Value::Array(v)
}
fn go_page(p: usize) {
    let Some(sh) = sheet_of(p) else { return };
    if he(&sh).offset_parent().is_none() { info::show_tab("all"); }
    let o = web_sys::ScrollIntoViewOptions::new(); o.set_block(web_sys::ScrollLogicalPosition::Center);
    sh.scroll_into_view_with_scroll_into_view_options(&o);
    with(|a| a.set_cur(p));
}
async fn shoot(p: usize, width: f64, stamps: bool, jpg: bool) -> Result<Value, String> {
    with(|a| lazy::one(a, p)); // 아직 그리지 않은 먼 페이지면 먼저 채움
    let sh = sheet_of(p).ok_or("페이지가 화면에 없습니다")?;
    let (w, h) = pan_wh()?;
    let f = jsx::func("snap", "sheet,wmm,hmm,width,stamps,type", SNAP).ok_or("페이지를 그림으로 만들지 못했습니다")?;
    let a = Array::of5(&sh, &w.into(), &h.into(), &width.clamp(300.0, 2400.0).into(), &stamps.into());
    a.push(&if jpg { "image/jpeg" } else { "image/png" }.into());
    let e = |x: JsValue| format!("페이지를 그림으로 만들지 못했습니다: {:?}", x);
    let r = JsFuture::from(f.apply(&JsValue::NULL, &a).map_err(e)?.dyn_into::<Promise>().map_err(e)?).await.map_err(e)?;
    let v: Value = serde_json::from_str(&r.as_string().unwrap_or_default()).map_err(|e| e.to_string())?;
    Ok(json!({"그림": v["data"], "꼴": if jpg { "image/jpeg" } else { "image/png" }, "너비": v["w"], "높이": v["h"], "못읽은그림": v["miss"], "걸린ms": v["ms"], "페이지": p + 1}))
}
fn pan_wh() -> Result<(f64, f64), String> { with(|a| { let e = a.pan_eff(); (fv(&e["w"]).max(1.0), fv(&e["h"]).max(1.0)) }).ok_or("화면이 바쁨".into()) }
fn clear_say() { for e in qa(".aibox,.aisay") { e.remove(); } }
fn say(v: &Value, who: &str) -> Result<Value, String> {
    let text = sv(&v["글"]);
    let (p, r) = match v["칸"].as_str().filter(|k| !k.is_empty()) {
        Some(k) => with(|a| kan_of(a, k).map(|k| (a.page_of(&k), v269::rect(a, &k)))).unwrap_or(Err("화면이 바쁨".into()))?,
        None => { let m: Vec<f64> = v["mm"].as_array().map(|x| x.iter().map(fv).collect()).unwrap_or_default(); (pg(v)?, if m.len() == 4 { [m[0], m[1], m[2], m[3]] } else { return Err("「칸」 또는 「페이지」 + 「mm」[x,y,너비,높이]가 필요합니다".into()); }) }
    };
    let (w, h) = with(|a| { let e = a.pan_eff(); (fv(&e["w"]).max(1.0), fv(&e["h"]).max(1.0)) }).unwrap_or((1.0, 1.0));
    let sh = sheet_of(p).ok_or("페이지가 화면에 없습니다")?;
    if v["남기기"].as_bool() != Some(true) { clear_say(); }
    let b = create("div", "aibox");
    for (k, x) in [("left", r[0] / w), ("top", r[1] / h), ("width", r[2] / w), ("height", r[3] / h)] { css(&b, k, &format!("{:.3}%", x * 100.0)); }
    sh.append_child(&b).ok();
    if !text.is_empty() {
        let s = create("div", "aisay");
        s.set_inner_html(r#"<b></b><span></span><button type="button" class="x" title="닫기">×</button>"#);
        if let Some(e) = s.query_selector("b").ok().flatten() { e.set_text_content(Some(who)); }
        if let Some(e) = s.query_selector("span").ok().flatten() { e.set_text_content(Some(&text.chars().take(400).collect::<String>())); }
        // 칸 오른쪽에 자리가 없으면 칸 안 왼쪽 위
        let right = (r[0] + r[2]) / w < 0.72;
        css(&s, "left", &format!("{:.3}%", if right { (r[0] + r[2] + 2.0) / w } else { (r[0] + 2.0) / w } * 100.0)); css(&s, "top", &format!("{:.3}%", (r[1] + 2.0) / h * 100.0));
        sh.append_child(&s).ok();
    }
    Ok(json!({"페이지": p + 1, "보임": he(&sh).offset_parent().is_some()}))
}
/// AI가 낼 수 없는 명령 (사람이 정한 잠금 · 묶음 지우기)
fn refuse(c: &Value) -> Option<String> { match sv(&c["명령"]).as_str() { "잠금" => Some("잠금은 작가님만 바꿀 수 있습니다".into()), "묶음.삭제" => Some("묶음을 지우는 것은 작가님만 할 수 있습니다".into()), "되돌리기" => Some("「내것.되돌리기」를 쓰세요".into()), _ => None } }
fn cmds_of(v: &Value) -> Result<Vec<Value>, String> {
    let l = match &v["명령"] { Value::Array(a) => a.clone(), Value::Object(_) => vec![v["명령"].clone()], _ => return Err("「명령」 목록이 필요합니다".into()) };
    if l.is_empty() { return Err("「명령」이 비어 있습니다".into()); }
    if let Some(e) = l.iter().find_map(refuse) { return Err(e); }
    Ok(l)
}
/// 명령 묶음을 화면에 (모두 되거나 하나도 안 됨)
async fn put_cmds(cmds: &[Value], who: &str) -> Result<Vec<String>, String> {
    let mut it = take::Item { title: String::new(), who: pas_core::rules::outside(who), prop: Value::Null, cmds: cmds.to_vec(), pics: vec![] };
    take::pics(&mut it).await?;
    take::run(vec![Ok(it)]).pop().unwrap_or(Err("화면이 바쁨".into())).map(|d| d.said)
}
async fn direct(v: &Value, who: &str) -> Result<Value, String> {
    let cmds = cmds_of(v)?;
    let h = Before::now();
    let said = put_cmds(&cmds, who).await?;
    let mut o = h.after()?;
    o["바꾼것"] = json!(said);
    Ok(o)
}
/// 손이 움직이기 전의 형편 — 끝난 뒤 되돌릴 자리를 하나로 모으고, 잠금이 바뀌었으면 도로 돌림
struct Before { undo: usize, lock: String, sig: u64, cont: bool }
impl Before {
    fn now() -> Before {
        let (undo, lock, sig) = with(|a| (a.undo.len(), json!(a.s.lock).to_string(), mark(a))).unwrap_or_default();
        Before { undo, lock, sig, cont: sig != 0 && sig == MINE.with(|m| m.get()) }
    }
    fn after(self) -> Result<Value, String> {
        let now = with(|a| (a.undo.len(), json!(a.s.lock).to_string(), mark(a))).ok_or("화면이 바쁨")?;
        if now.1 != self.lock {
            let mut left = now.0.saturating_sub(self.undo).max(1);
            while left > 0 && with(|a| json!(a.s.lock).to_string()).as_deref() != Some(self.lock.as_str()) { super::undo(); left -= 1; }
            return Err("잠금은 작가님만 바꿀 수 있어 도로 돌려 놓았습니다".into());
        }
        let changed = now.2 != self.sig;
        for _ in (if self.cont || !changed { 0 } else { 1 })..now.0.saturating_sub(self.undo) { info::drop_last(); }
        if changed || self.cont { MINE.with(|m| m.set(now.2)); }
        let mut o = json!({"바뀜": changed});
        if changed { o["되돌리기"] = json!("작가님 Ctrl+Z 한 번, 또는 screen_apply undo:true"); }
        if let Some(c) = q("#cfm.on") { o["물음"] = json!(format!("화면에 물음이 떴습니다 — 작가님이 답하셔야 합니다: {}", c.text_content().unwrap_or_default().chars().take(200).collect::<String>())); }
        if let Some(t) = q(".toast.on").and_then(|t| t.text_content()) { o["화면알림"] = json!(t); }
        Ok(o)
    }
}
// ───────────────────────── 손 ─────────────────────────
/// 손이 닿는 곳: 페이지 · 왼쪽 도구 · 오른쪽 설정 · 칸 위 도구 · 보기 방식 · 탭. 새로 생기는 창은 여기 적기 전에는 못 누름
const REACH: &str = ".sheet,#side,.ltb,#ltPop,#cellBar,#rtb,#ftb,.mn.cxm,#tabs,#mView,#mImg,#mBlk,#zIn,#zOut,#zFit,#snapBox,#snapPop";
const NEVER: &str = "[data-lk],input[type=file],input[type=password],a[href]";
fn reach(e: &Element) -> bool { e.closest(REACH).ok().flatten().is_some() && e.closest(NEVER).ok().flatten().is_none() }
fn ctl_name(e: &Element) -> String {
    let first = |t: Option<String>| t.map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty());
    let field = matches!(e.tag_name().as_str(), "INPUT" | "SELECT" | "TEXTAREA");
    let around = || first(e.closest("label").ok().flatten().and_then(|l| l.text_content())).or_else(|| first(e.previous_element_sibling().and_then(|p| p.text_content()))).or_else(|| first(e.parent_element().and_then(|p| p.query_selector(".sl,label,b").ok().flatten()).and_then(|p| p.text_content())));
    let own = || first(e.text_content());
    let attr = |k: &str| first(e.get_attribute(k));
    let n = if field { attr("aria-label").or_else(around).or_else(|| attr("title")).or_else(|| attr("placeholder")) } else { attr("aria-label").or_else(own).or_else(|| attr("title")) };
    n.unwrap_or_else(|| "(이름 없음)".into()).chars().take(60).collect()
}
/// 지금 보이는 단추와 입력칸 (이름이 같은 것은 「이름 #2」)
fn ctls() -> Vec<(String, Element)> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    qa("button,input,select,textarea,[role=button],[data-act],summary,.tab,.mn.cxm .mi").into_iter()
        .filter(|e| reach(e) && e.closest(".sheet").ok().flatten().is_none() && { let r = e.get_bounding_client_rect(); r.width() > 1.0 && r.height() > 1.0 })
        .map(|e| { let n = ctl_name(&e); let c = seen.entry(n.clone()).or_insert(0); *c += 1; (if *c > 1 { format!("{} #{}", n, c) } else { n }, e) }).collect()
}
fn find_ctl(want: &str) -> Result<Element, String> {
    let l = ctls();
    if let Some(x) = l.iter().find(|x| x.0 == want) { return Ok(x.1.clone()); }
    let m: Vec<&(String, Element)> = l.iter().filter(|x| x.0.contains(want)).collect();
    match m.as_slice() {
        [x] => Ok(x.1.clone()),
        [] => Err(format!("「{}」 단추가 보이지 않거나 AI가 누를 수 없는 단추입니다 — screen_find what:단추 로 확인하세요", want)),
        _ => Err(format!("「{}」에 맞는 단추가 여럿입니다: {}", want, m.iter().take(8).map(|x| x.0.as_str()).collect::<Vec<_>>().join(" · "))),
    }
}
/// 부탁의 자리 → 창 안 좌표. scroll = 안 보이면 굴려서 보이게
async fn point(v: &Value, scroll: bool) -> Result<(f64, f64), String> {
    let mid = |e: &Element| { let r = e.get_bounding_client_rect(); (r.left() + r.width() / 2.0, r.top() + r.height() / 2.0) };
    let seen = |p: (f64, f64)| p.0 >= 0.0 && p.1 >= 0.0 && doc().element_from_point(p.0 as f32, p.1 as f32).map(|e| reach(&e)).unwrap_or(false);
    let near = || { let o = web_sys::ScrollIntoViewOptions::new(); o.set_block(web_sys::ScrollLogicalPosition::Center); o.set_inline(web_sys::ScrollLogicalPosition::Nearest); o };
    if let Some(w) = v["단추"].as_str().filter(|x| !x.is_empty()) {
        let e = find_ctl(w)?;
        if !seen(mid(&e)) && scroll { e.scroll_into_view_with_scroll_into_view_options(&near()); sleep(250).await; }
        let p = mid(&e);
        return if seen(p) { Ok(p) } else { Err(format!("「{}」 단추가 다른 것에 가려져 있습니다", w)) };
    }
    let mm: Vec<f64> = v["mm"].as_array().map(|x| x.iter().map(fv).collect()).unwrap_or_default();
    if !mm.is_empty() && mm.len() != 2 { return Err("mm는 [x, y] 두 수".into()); }
    let mut own = None;
    let (p, x, y) = match v["칸"].as_str().filter(|k| !k.is_empty()) {
        Some(k) => { let (p, r) = with(|a| kan_of(a, k).map(|k| (a.page_of(&k), v269::rect(a, &k)))).unwrap_or(Err("화면이 바쁨".into()))?; own = with(|a| kan_of(a, k).ok()).flatten().map(|k| (k, r)); if mm.len() == 2 { (p, r[0] + mm[0], r[1] + mm[1]) } else { (p, r[0] + r[2] / 2.0, r[1] + r[3] / 2.0) } }
        None => { if mm.len() != 2 { return Err("어디인지 kan, button, 또는 page와 mm으로 알려 주세요".into()); } (pg(v)?, mm[0], mm[1]) }
    };
    let (w, h) = pan_wh()?;
    if !(0.0..=w).contains(&x) || !(0.0..=h).contains(&y) { return Err(format!("페이지 밖입니다 (페이지는 {}×{}mm)", w, h)); }
    let sh = sheet_of(p).ok_or("페이지가 화면에 없습니다")?;
    if he(&sh).offset_parent().is_none() { if !scroll { return Err("그 페이지는 지금 화면에 없습니다".into()); } info::show_tab("all"); sleep(200).await; }
    let at = || { let r = sh.get_bounding_client_rect(); (r.left() + r.width() * x / w, r.top() + r.height() * y / h) };
    if !seen(at()) && scroll {
        let m = create("i", ""); m.set_attribute("style", &format!("position:absolute;width:1px;height:1px;left:{:.3}%;top:{:.3}%", x / w * 100.0, y / h * 100.0)).ok();
        sh.append_child(&m).ok(); m.scroll_into_view_with_scroll_into_view_options(&near()); m.remove();
        sleep(350).await;
    }
    let q = at();
    if let Some((k, r)) = own {
        // 다른 칸이 위에 겹쳐 있으면 그 칸을 잘못 누르지 않도록, 이 칸이 보이는 자리를 찾음
        let hit = |p: (f64, f64)| seen(p) && doc().element_from_point(p.0 as f32, p.1 as f32).and_then(|e| e.closest(&format!(".blk[data-k={}]", json!(k))).ok().flatten()).is_some();
        if hit(q) { return Ok(q); }
        let b = sh.get_bounding_client_rect();
        let part = [0.5, 0.3, 0.7, 0.15, 0.85, 0.05, 0.95];
        let spot = |i: f64, j: f64| (b.left() + b.width() * (r[0] + r[2] * i) / w, b.top() + b.height() * (r[1] + r[3] * j) / h);
        if mm.is_empty() { for j in part { for i in part { let p = spot(i, j); if hit(p) { return Ok(p); } } } }
        return Err(if seen(q) { "그 칸의 그 자리는 위에 겹친 다른 칸에 가려져 있습니다".into() } else { "그 자리가 화면 밖이거나 다른 창에 가려져 있습니다".to_string() });
    }
    if seen(q) { return Ok(q); }
    Err("그 자리가 화면 밖이거나 다른 창에 가려져 있습니다".into())
}
/// 마우스 일 하나 (점으로 자리도 보여 줌)
fn mouse(p: (f64, f64), o: Value) -> Result<(), String> {
    HANDT.with(|h| h.set(perf()));
    let d = q("#aiPtr").unwrap_or_else(|| { let d = create("div", ""); d.set_id("aiPtr"); if let Some(b) = doc().body() { b.append_child(&d).ok(); } d });
    cls(&d, "off", false); css(&d, "left", &format!("{}px", p.0)); css(&d, "top", &format!("{}px", p.1));
    let f = jsx::func("hand", "x,y,o", HANDJS).ok_or("손을 준비하지 못했습니다")?;
    let o = js_sys::JSON::parse(&o.to_string()).map_err(|_| "손을 준비하지 못했습니다")?;
    f.call3(&JsValue::NULL, &p.0.into(), &p.1.into(), &o).map(|_| ()).map_err(|_| "누르지 못했습니다".into())
}
async fn press(v: &Value) -> Result<Value, String> {
    let p = point(v, true).await?;
    let (n, b, sh) = (if v["두번"] == true { 2 } else { 1 }, if v["오른쪽"] == true { 2 } else { 0 }, v["shift"] == true);
    let h = Before::now();
    let what = doc().element_from_point(p.0 as f32, p.1 as f32).map(|e| match e.closest(".blk[data-k]").ok().flatten() { Some(b) => format!("칸 {}", data(&b, "k")), None => ctl_name(&e.closest("button,input,select,textarea,[role=button],[data-act],.tab,.mi").ok().flatten().unwrap_or(e)) });
    for i in 1..=n {
        mouse(p, json!({"t": "move"}))?;
        mouse(p, json!({"t": "down", "b": b, "d": true, "n": i, "shift": sh}))?; sleep(40).await;
        mouse(p, json!({"t": "up", "b": b, "n": i, "shift": sh}))?;
        mouse(p, json!({"t": if b == 2 { "contextmenu" } else { "click" }, "b": b, "n": i, "shift": sh}))?;
    }
    if n == 2 { mouse(p, json!({"t": "dblclick", "n": 2}))?; }
    sleep(180).await;
    let mut o = h.after()?;
    o["누른것"] = json!(what); o["고른칸"] = json!(with(|a| multi::targets(a)));
    Ok(o)
}
async fn pull(v: &Value, n: u64) -> Result<Value, String> {
    let a = point(&v["부터"], true).await?;
    // 놓을 곳은 굴리지 않음 (굴리면 잡은 곳이 달아남)
    let b = point(&v["까지"], false).await.map_err(|e| format!("놓을 곳: {} — 화면을 작게 하거나 가까운 곳으로 나눠 끄세요", e))?;
    let (sh, alt) = (v["shift"] == true, v["alt"] == true);
    let ev = |t: &str, d: bool| json!({"t": t, "d": d, "shift": sh, "alt": alt});
    let (h, t0) = (Before::now(), perf());
    // 누를 때 Alt면 화면은 네모로 고르기를 시작함: 붙기 없이 끌 때는 누른 뒤부터 Alt
    mouse(a, json!({"t": "down", "d": true, "shift": sh}))?;
    let steps = 12;
    for i in 1..=steps {
        sleep(18).await;
        // 작가가 만졌거나 멈췄으면 놓지 않고 그만둠
        if halted(n).is_some() || TOUCH.with(|t| t.get()) > t0 {
            if with(dragx::cancel) != Some(true) { mouse(a, ev("move", true))?; mouse(a, ev("up", false))?; }
            sleep(60).await;
            let back = Before { undo: h.undo, lock: h.lock.clone(), sig: h.sig, cont: h.cont };
            if with(|x| mark(x)) != Some(back.sig) { super::undo(); }
            return Err(if halted(n).is_some() { "작가님이 멈춰 끌던 것을 그만두었습니다" } else { "작가님이 만지셔서 끌던 것을 그만두고 되돌렸습니다" }.into());
        }
        let k = i as f64 / steps as f64;
        mouse((a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k), ev("move", true))?;
    }
    sleep(30).await;
    mouse(b, ev("up", false))?;
    sleep(200).await;
    let mut o = h.after()?;
    o["고른칸"] = look()["고른칸"].clone();
    Ok(o)
}
async fn typing(v: &Value) -> Result<Value, String> {
    let h = Before::now();
    let field = v["단추"].as_str().map(|x| !x.is_empty()).unwrap_or(false);
    let kan = v["칸"].as_str().map(|x| !x.is_empty()).unwrap_or(false) || v["mm"].is_array();
    if field { let _ = point(v, true).await?; let e = find_ctl(&sv(&v["단추"]))?; let _ = he(&e).focus(); }
    if kan && !field { press(&{ let mut x = v.clone(); x["두번"] = json!(true); x }).await?; }
    HANDT.with(|h| h.set(perf()));
    let e = doc().active_element().filter(|e| e.tag_name() != "BODY");
    if let Some(e) = &e { if !reach(e) { return Err("지금 커서가 있는 곳에는 AI가 글을 넣을 수 없습니다".into()); } }
    if kan && !field && e.as_ref().map(|e| e.get_attribute("contenteditable").as_deref() != Some("true") && e.tag_name() != "TEXTAREA" && e.tag_name() != "INPUT").unwrap_or(true) { return Err("그 칸은 글을 바로 고칠 수 없습니다 (잠겼거나 글 칸이 아님)".into()); }
    let f = jsx::func("type", "o", TYPEJS).ok_or("손을 준비하지 못했습니다")?;
    let go = |o: Value| -> Result<(), String> {
        let o = js_sys::JSON::parse(&o.to_string()).map_err(|_| "넣지 못했습니다")?;
        match f.call1(&JsValue::NULL, &o).map_err(|_| "넣지 못했습니다")?.as_string() { Some(t) if t.is_empty() => Ok(()), Some(t) => Err(t), None => Err("넣지 못했습니다".into()) }
    };
    if v["글"].is_string() { go(json!({"글": v["글"], "이어서": v["이어서"]}))?; }
    if let Some(k) = v["글쇠"].as_str() { sleep(60).await; go(json!({"글쇠": k}))?; }
    else if e.as_ref().map(|e| e.get_attribute("contenteditable").as_deref() == Some("true")).unwrap_or(false) { if let Some(e) = &e { let _ = he(e).blur(); } }
    sleep(200).await;
    let mut o = h.after()?;
    o["고른칸"] = json!(with(|a| multi::targets(a)));
    Ok(o)
}
/// 문서 전체에서 그 글이 든 칸 (표 · 조각 글도)
fn seek(v: &Value) -> Result<Value, String> {
    let t = sv(&v["글"]).to_lowercase();
    if t.trim().is_empty() { return Err("찾을 글(text)이 필요합니다".into()); }
    let only = if v["페이지"].is_null() { None } else { Some(pg(v)?) };
    let d = live_doc().ok_or("화면이 바쁨")?;
    let mut out = vec![];
    for p in (0..d.page_count()).filter(|p| only.map(|o| o == *p).unwrap_or(true)) { for k in d.page_keys(p) {
        let i = d.kan_info(&k);
        let all = format!("{} {}", d.text(&k), i);
        let low = all.to_lowercase();
        let Some(at) = low.find(&t) else { continue };
        let c = low[..at].chars().count();
        out.push(json!({"칸": k, "페이지": p + 1, "이름": d.label(&k), "앞뒤": all.chars().skip(c.saturating_sub(20)).take(40 + t.chars().count()).collect::<String>()}));
    } }
    let n = out.len(); out.truncate(100);
    Ok(json!({"찾은것": out, "모두": n}))
}
fn undo_mine() -> Result<Value, String> {
    if with(|a| mark(a)).map(|m| m != 0 && m == MINE.with(|x| x.get())) != Some(true) { return Err("그 뒤에 작가님이 고치셨거나 되돌릴 것이 없습니다".into()); }
    super::undo(); MINE.with(|x| x.set(0));
    Ok(json!({"되돌림": true}))
}
/// 하려는 일을 쉬운 말로
fn what_of(name: &str, v: &Value) -> String {
    let at = |v: &Value| -> String {
        if let Some(k) = v["칸"].as_str().filter(|k| !k.is_empty()) { return with(|a| kan_of(a, k).ok().map(|k| format!("{}페이지 「{}」", a.page_of(&k) + 1, chk::name_of(a, &k)))).flatten().unwrap_or_else(|| k.to_string()); }
        if let Some(b) = v["단추"].as_str().filter(|k| !k.is_empty()) { return format!("「{}」", b); }
        pg(v).map(|p| format!("{}페이지", p + 1)).unwrap_or_else(|_| "화면".into())
    };
    match name {
        "화면.보기" => "지금 화면".into(), "페이지.읽기" => format!("{}의 글", at(v)), "페이지.찍기" => format!("{}를 그림으로", at(v)), "문서.꺼내기" => "문서 내용".into(),
        "문제.찾기" => "넘침 · 겹침 찾기".into(), "글.찾기" => format!("「{}」 찾기", sv(&v["글"]).chars().take(20).collect::<String>()), "단추.찾기" => "단추 찾기".into(), "말.하기" => "화면에 말 붙이기".into(), "말.지우기" => "붙인 말 지우기".into(),
        "페이지.가기" => format!("{}로 가기", at(v)), "칸.고르기" => if v["칸"].is_array() { "칸 여럿 고르기".into() } else { format!("{} 고르기", at(v)) }, "누르기" => format!("{} 누르기", at(v)), "끌기" => format!("{}에서 끌기", at(&v["부터"])), "입력" => format!("{}에 글 넣기", at(v)),
        "명령.바로" => { let d = sv(&v["설명"]); if d.is_empty() { "문서 고치기".into() } else { d.chars().take(60).collect() } } "내것.되돌리기" => "AI가 한 것 되돌리기".into(), _ => name.to_string(),
    }
}
fn is_hand(n: &str) -> bool { matches!(n, "페이지.가기" | "칸.고르기" | "누르기" | "끌기" | "입력" | "명령.바로" | "내것.되돌리기") }
async fn run(n: u64, name: String, v: Value, who: String, patience: f64) {
    WHO.with(|w| *w.borrow_mut() = who.clone());
    let hand = is_hand(&name);
    if hand && LEVEL.with(|l| *l.borrow() != "손") { return send(json!({"꼴": "답", "번호": n, "됨": false, "까닭": "작가님이 허락한 시간이 끝났습니다"})); }
    if let Err(mut e) = if hand { yield_to(patience, n).await } else { halted(n).map_or(Ok(()), Err) } { e["번호"] = json!(n); e["꼴답"] = e["꼴"].clone(); e["꼴"] = json!("답"); return send(e); }
    if hand { MOVING.with(|m| m.set(true)); HANDT.with(|h| h.set(perf())); }
    let what = format!("{}가 {} — {}", who, if hand { "움직이는 중" } else { "보는 중" }, what_of(&name, &v));
    bar_job(&what, true);
    let r: Result<Value, String> = match name.as_str() {
        "화면.보기" => Ok(look()),
        "페이지.읽기" => pg(&v).and_then(|p| { let d = live_doc().ok_or("화면이 바쁨")?; let mut x = d.page_detail(p).ok_or("페이지가 없습니다")?; x["페이지"] = json!(p + 1); x["문제"] = sniff(Some(p)); Ok(x) }),
        "문서.꺼내기" => with(|a| save::pack_doc(a, false).0).map(|d| json!({"파일": file_now(), "문서": d})).ok_or("화면이 바쁨".into()),
        "페이지.찍기" => match pg(&v) { Ok(p) => shoot(p, v["너비"].as_f64().unwrap_or(1200.0), v["도장"].as_bool().unwrap_or(false), v["꼴"] != "png").await, Err(e) => Err(e) },
        "문제.찾기" => if v["페이지"].is_null() { Ok(json!({"문제": sniff(None)})) } else { pg(&v).map(|p| json!({"문제": sniff(Some(p))})) },
        "페이지.가기" => pg(&v).map(|p| { go_page(p); json!({"페이지": p + 1}) }),
        "칸.고르기" => {
            let l: Vec<String> = match &v["칸"] { Value::Array(a) => a.iter().map(sv).collect(), x => vec![sv(x)] };
            let ks: Result<Vec<String>, String> = with(|a| l.iter().map(|k| kan_of(a, k)).collect()).unwrap_or(Err("화면이 바쁨".into()));
            ks.map(|ks| {
                if let Some(p) = with(|a| a.page_of(&ks[0])) { go_page(p); }
                if ks.len() == 1 { with(|a| { if a.mode == Mode::View { a.set_mode(Mode::Blk); } multi::clear(); a.select(&ks[0]); }); } else { multi::set_many(ks); }
                look()["고른칸"].clone()
            })
        }
        "말.하기" => say(&v, &who),
        "말.지우기" => { clear_say(); Ok(json!({})) }
        "글.찾기" => seek(&v),
        "단추.찾기" => { let w = sv(&v["글"]); let l: Vec<Value> = ctls().into_iter().filter(|x| w.is_empty() || x.0.contains(&w)).map(|(n, e)| { let mut o = json!({"단추": n}); if let Some(i) = e.dyn_ref::<HtmlInputElement>() { o["종류"] = json!("입력칸"); o["값"] = if matches!(i.type_().as_str(), "checkbox" | "radio") { json!(i.checked()) } else { json!(i.value().chars().take(80).collect::<String>()) }; } else if let Some(i) = e.dyn_ref::<web_sys::HtmlSelectElement>() { o["종류"] = json!("고르기"); o["값"] = json!(i.value()); } o }).collect(); let n = l.len(); Ok(json!({"찾은것": l.into_iter().take(150).collect::<Vec<_>>(), "모두": n})) }
        "누르기" => press(&v).await,
        "끌기" => pull(&v, n).await,
        "입력" => typing(&v).await,
        "명령.바로" => direct(&v, &who).await,
        "내것.되돌리기" => undo_mine(),
        _ => Err(format!("이 화면이 모르는 일: {}", name)),
    };
    if hand { MOVING.with(|m| m.set(false)); HANDT.with(|h| h.set(perf())); }
    bar_job(&format!("{}{}", what, if r.is_ok() { "" } else { " (못 했습니다)" }), false);
    send(match r { Ok(x) => json!({"꼴": "답", "번호": n, "됨": true, "값": x}), Err(e) => json!({"꼴": "답", "번호": n, "됨": false, "까닭": e}) });
}

// ───────────────────────── 귀 ─────────────────────────
/// 기록(log.rs)이 남을 때 — 작가가 고친 것 · 도장
/// 돌려줌: 기록에 적을 이름 (AI의 손이 한 것이면 AI 이름)
pub fn on_log(who: &str, cmds: &[Value]) -> String {
    if who != "화면" { return who.into(); }
    let h = HANDT.with(|x| x.get());
    if h > TOUCH.with(|x| x.get()) && (MOVING.with(|m| m.get()) || perf() - h < 700.0) { return WHO.with(|w| w.borrow().clone()); }
    for c in cmds {
        let n = sv(&c["명령"]);
        let p = cmd::page_of_cmd(c).map(|p| p + 1);
        if n.starts_with("도장.") { send(json!({"꼴": "일어남", "종류": n, "페이지": p, "칸": c["칸"], "도장번호": c["번호"], "메모": c["메모"]})); }
        else { send(json!({"꼴": "일어남", "종류": "고침", "명령": n, "페이지": p, "칸": c["칸"]})); }
    }
    who.into()
}
/// 0.7초마다: 보는 페이지 · 고른 칸 · 저장이 달라졌으면 알림
fn beat() {
    let Some((p, ks)) = with(|a| (a.cur, multi::targets(a))) else { return };
    let f = file_now();
    let s = format!("{}|{}|{}", p, ks.join(","), f);
    let old = LAST.with(|l| l.replace(s.clone()));
    if old == s { return; }
    send(json!({"꼴": "창상태", "파일": f, "페이지": p + 1, "고른칸": ks}));
    if !old.is_empty() { let of = old.rsplit('|').next().unwrap_or("").to_string(); send(if of != f { json!({"꼴": "일어남", "종류": "저장", "파일": f}) } else { json!({"꼴": "일어남", "종류": "고름", "페이지": p + 1, "고른칸": ks}) }); }
}
fn touched(e: &web_sys::Event) {
    if !e.is_trusted() { return; }
    let t = perf();
    TOUCH.with(|x| x.set(t));
    if t - SENT.with(|x| x.get()) > 2000.0 { SENT.with(|x| x.set(t)); send(json!({"꼴": "만짐"})); }
}

// ───────────────────────── 줄 잇기 ─────────────────────────
pub fn on_msg(v: Value) {
    match sv(&v["꼴"]).as_str() {
        "일" => { let (n, name, val, who, p) = (v["번호"].as_u64().unwrap_or(0), sv(&v["이름"]), v["값"].clone(), sv(&v["누가"]), v["양보"].as_f64().unwrap_or(8000.0)); spawn_local(run(n, name, val, who, p)); }
        "이름" => NAME.with(|n| *n.borrow_mut() = sv(&v["창"])),
        "취소" => { GONE.with(|g| g.borrow_mut().insert(v["번호"].as_u64().unwrap_or(0))); }
        "상태" => {
            LEVEL.with(|l| *l.borrow_mut() = sv(&v["허용"]));
            let was = STOP.with(|s| s.replace(v["멈춤"] == true));
            if v["멈춤"] == true { if !was { bar(STOPPED, false); } }
            else if was { bar("AI에게 다시 맡겼습니다", false); }
            else {
                let l = sv(&v["허용"]);
                if l == "손" { unask(); }
                if q("#aiBar.on").is_some() { bar(match l.as_str() { "손" => "AI가 화면을 움직일 수 있습니다 (30분). 되돌리기 Ctrl+Z", "끔" => "AI가 화면을 보지 못합니다", _ => "AI가 화면을 보기만 합니다. 고칠 것은 제안으로 받습니다" }, false); }
            }
        }
        "파일바뀜" if sv(&v["파일"]) == file_now() => file_bar(&sv(&v["파일"])),
        "물음" => ask_hand(&sv(&v["누가"]), &what_of(&sv(&v["이름"]), &v["값"])),
        "물음끝" => unask(),
        "제안옴" => propose::poke(),
        "밖에서열기" => spawn_local(winlink::check()),
        _ => {}
    }
}
/// 연 문서 파일이 바깥(AI가 바로 저장 · 다른 창)에서 바뀜
fn file_bar(f: &str) {
    if q("#aiFile").is_some() { return; }
    let b = create("div", ""); b.set_id("aiFile");
    b.set_inner_html(r#"<span>열어 둔 문서 파일이 화면 밖에서 바뀌었습니다. 지금 화면에는 아직 없습니다.</span><button data-f="open">바뀐 문서 열기</button><button data-f="keep">지금 화면 그대로</button>"#);
    if let Some(x) = doc().body() { x.append_child(&b).ok(); }
    let f = f.to_string();
    listen::<MouseEvent>(&b.clone(), "click", None, move |e| {
        let Some(x) = closest(&e.target(), "[data-f]") else { return };
        b.remove();
        if data(&x, "f") == "open" { let f = f.clone(); spawn_local(async move { save::auto_save(true).await; pg::open_base(f, None).await; }); }
    });
}
fn connect() {
    let Some(tok) = Reflect::get(&win(), &"__pasToken".into()).ok().and_then(|v| v.as_string()) else { return };
    let Ok(host) = win().location().host() else { return };
    let Ok(ws) = WebSocket::new(&format!("ws://{}/api/live?t={}", host, tok)) else { return };
    let on = |ev: &str, c: Closure<dyn FnMut(web_sys::Event)>| { let _ = ws.add_event_listener_with_callback(ev, c.as_ref().unchecked_ref()); c.forget(); };
    on("open", Closure::new(|_| { LAST.with(|l| l.borrow_mut().clear()); send(json!({"꼴": "인사", "파일": file_now(), "바탕": with(|a| a.plan_name.clone()), "페이지수": with(|a| a.plan["쪽"].as_array().map(|x| x.len()))})); beat(); }));
    on("message", Closure::new(|e: web_sys::Event| { if let Some(v) = e.dyn_into::<MessageEvent>().ok().and_then(|m| m.data().as_string()).and_then(|t| serde_json::from_str(&t).ok()) { on_msg(v); } }));
    on("close", Closure::new(|_| { WS.with(|w| *w.borrow_mut() = None); NAME.with(|n| n.borrow_mut().clear()); let c = Closure::once_into_js(connect); let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 3000); }));
    WS.with(|w| *w.borrow_mut() = Some(ws));
}
/// 이 화면의 AI 띠와 물음 창 (여기를 누르는 것은 「작품을 만지는 중」이 아님)
/// 멈춤 알림 (띠가 접힌 뒤에도 어디서 다시 맡기는지 알게)
const STOPPED: &str = "AI를 멈췄습니다 — 다시 맡기려면 AI 메뉴의 「AI에게 화면 맡기기」";
const MINE_UI: &str = "#aiBar,#aiAsk,.aisay,#aiFile";
pub fn wire() {
    if !(pg::server() || memweb::ai()) || vq::print_win() { return; }
    build();
    let c = Closure::<dyn FnMut()>::new(|| bar(if STOP.with(|s| s.get()) { STOPPED } else { match LEVEL.with(|l| l.borrow().clone()).as_str() { "손" => "AI가 화면을 움직일 수 있습니다", "끔" => "AI가 화면을 보지 못합니다", _ => "AI가 화면을 보기만 합니다" } }, false));
    let _ = Reflect::set(&win(), &"__sianAiBar".into(), c.as_ref()); c.forget(); // 「AI」 메뉴가 부름
    // 채팅(chat.rs)이 쓰는 페이지 그림: __sianSnap(페이지 0부터, 너비) → Promise<JSON 글>
    let c = Closure::<dyn FnMut(f64, f64) -> Promise>::new(|p: f64, w: f64| wasm_bindgen_futures::future_to_promise(async move { shoot(p.max(0.0) as usize, w, true, true).await.map(|v| v.to_string().into()).map_err(|e| e.into()) }));
    let _ = Reflect::set(&win(), &"__sianSnap".into(), c.as_ref()); c.forget();
    hub::cap::<PointerEvent>("pointerdown", |e| { if e.is_trusted() && closest(&e.target(), MINE_UI).is_none() { DOWN.with(|d| d.set(true)); touched(&e); } });
    for ev in ["pointerup", "pointercancel"] { hub::cap::<PointerEvent>(ev, |e| { if !e.is_trusted() { return; } DOWN.with(|d| d.set(false)); if closest(&e.target(), MINE_UI).is_none() { touched(&e); } }); }
    hub::cap::<KeyboardEvent>("keydown", |e| {
        if !e.is_trusted() || e.key() != "Escape" || STOP.with(|s| s.get()) || matches!(busy(), Some("작가님이 끌고 있음" | "작가님이 글을 쓰는 중")) { return; }
        if q("#aiAsk").is_some() { unask(); send(json!({"꼴": "거절"})); } else if handy() { stop(); } else { return; }
        e.prevent_default(); e.stop_immediate_propagation();
    });
    hub::cap::<KeyboardEvent>("keydown", |e| { if e.is_trusted() { KEY.with(|k| k.set(perf())); } touched(&e); });
    { let c = Closure::<dyn FnMut(WheelEvent)>::new(|e: WheelEvent| touched(&e)); let _ = win().add_event_listener_with_callback("wheel", c.as_ref().unchecked_ref()); c.forget(); }
    listen::<web_sys::FocusEvent>(&win().into(), "blur", None, |_| DOWN.with(|d| d.set(false)));
    listen::<MouseEvent>(&doc().into(), "click", None, |e| { if let Some(s) = closest(&e.target(), ".aisay .x") { if let Some(b) = s.closest(".aisay").ok().flatten() { b.remove(); } for x in qa(".aibox") { x.remove(); } } });
    let c = Closure::<dyn FnMut()>::new(beat);
    let _ = win().set_interval_with_callback_and_timeout_and_arguments_0(c.as_ref().unchecked_ref(), 700); c.forget();
    if memweb::ai() { webhub::wire(); } else { connect(); }
}
